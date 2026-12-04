# Builds the Traffic tab's JSON: for each world and round, the traffic between our AS and every other AS,
# per class, with how much arrived on time, so the page can extrude each AS by the home value at stake.
#
# Two layers, because no file on disk gives the true far end in both directions:
#   in:  inbound by ORIGIN AS. From our switch diary's sampled traces (delivery.csv, a4_diary), whose
#        `remote` is the first hop of the trace, the sending switch. Sampled volumes are scaled per class so
#        their total matches the meters' inbound total (the diary's own volume estimate runs about 10x low).
#        Without a decoded diary, falls back to the meter readings by neighbour (next hop, exact Mb).
#   out: outbound by NEXT-HOP AS. From the meter readings (exact Mb and end-to-end on-time/late/lost). The
#        diary's outbound `remote` is also the next hop (first non-own switch), so it adds nothing per AS; it
#        does add two tiles the meters cannot see: traffic dropped inside our AS before it left (destination
#        unknown) and traffic that never left our AS (shown on our own tile).
# Both layers include company and transit traffic: neither the diary nor the meters can tell a home packet
# from a company packet, so dollars at home prices are an upper-bound reading, reconciled per class against
# the statement's home offered_mb / on_time_mb.
import csv
import hashlib
import json
import subprocess
from collections import defaultdict
from pathlib import Path

from tools.money import diary, inputs
from tools.traffic import replay, ideal
from tools.money.rules import Rules, load_rules

REPO_ROOT = Path(__file__).resolve().parents[2]
RULES_FILE = REPO_ROOT / "rules.json"
TIER1_AS = 100
INSIDE = "inside"  # out-layer tile: dropped inside our AS before leaving it, destination unknown
MIN_SAMPLES = 20  # below this many sampled packets in a class, scale it with the pooled factor
RELATION_ORDER = ("provider", "customer", "backup_provider", "backup_customer", "peer")


def build(api_roots: list[Path], log_roots: list[Path], rules_path: Path = RULES_FILE, *, replay_roots: list[Path] | None = None) -> dict:
    """Traffic per AS for every world and round on disk. Each round says which source each layer used."""
    api_roots = [Path(root) for root in api_roots]
    state = _load_state(api_roots)
    rules = load_rules(rules_path)
    raw_rules = json.loads(Path(rules_path).read_text())
    rounds = []
    for files in inputs.find_rounds(api_roots, [Path(root) for root in log_roots]):
        try:
            result = round_traffic(files, state, rules, decode_delivery(files.log))
            result["duration_s"] = meter_duration(files.readings)
            result["duration_source"] = "contiguous meter windows from 0 s" if result["duration_s"] else None
            try:
                replay_file = replay.find_replay(files.world, files.round, replay_roots or [])
                result["replay"] = (replay.analyze(replay_file, result["as_id"], files.readings, raw_rules, result["duration_s"])
                                    if replay_file else {"status": "missing", "error": "No saved replay for this world and round."})
            except (OSError, ValueError, KeyError, TypeError) as error:
                result["replay"] = {"status": "error", "error": str(error)}
            if result["replay"]["status"] == "ok":
                result["replay"] = {**result["replay"], "income_allocation": replay.allocate_income(
                    result["replay"], result["statement"], raw_rules)}
            result["company_estimate"] = company_estimate(files, state, raw_rules)
            try:
                result["ideal_expected"] = ideal.expected(raw_rules, state.get("worlds", {}).get(str(files.world), {}),
                                                         result["as_id"], result["duration_s"], inputs.load_statement(files.statement))
                result["ideal_expected"]["rules_sha256"] = hashlib.sha256(Path(rules_path).read_bytes()).hexdigest()
            except (KeyError, ValueError, TypeError) as error:
                result["ideal_expected"] = {"error": str(error)}
            rounds.append(result)
        except (KeyError, ValueError, TypeError, ZeroDivisionError) as error:
            rounds.append({"world": files.world, "round": files.round,
                           "error": f"{type(error).__name__}: {error} (statement {files.statement})"})
    return {
        "as_of": state.get("as_of"),
        "team": state.get("team"),
        "classes": [{"name": rule.name, "company": rule.company, "home_price_per_mb": rule.home_price_per_mb,
                     "target_ms": rule.target_ms} for rule in rules.classes.values()],
        "worlds": {str(world): _world_map(state, world) for world in sorted({entry["world"] for entry in rounds})},
        "rounds": rounds,
    }


def _load_state(api_roots: list[Path]) -> dict:
    path = next((root / "state.json" for root in api_roots if (root / "state.json").is_file()), None)
    if path is None:
        raise ValueError(f"no state.json in {[str(root) for root in api_roots]}")
    return json.loads(path.read_text())


def company_estimate(files: inputs.RoundFiles, state: dict, raw_rules: dict) -> dict:
    """Expected traffic involving company sites through our AS; not measured packet outcomes.

    Published company rates are already per AS. Web/Video go to sector homes;
    Calls also return at the same rate. Trading goes to every outside-sector AS,
    with the same rate returning. Never derive traffic Mb from contract dollars.
    """
    end = meter_duration(files.readings)
    if end is None:
        return {"error": "No complete positive meter window available to estimate the round duration."}
    world = state.get("worlds", {}).get(str(files.world), {})
    sector = world.get("seat", {}).get("sector")
    local = [s["as_id"] for s in world.get("map", []) if s["sector"] == sector]
    remote = [s["as_id"] for s in world.get("map", []) if s["sector"] != sector]
    count = raw_rules["world"]["ases_per_sector"]
    if sector is None or len(local) != count or len(remote) != raw_rules["world"]["ases_per_world"] - count:
        return {"error": "A complete world map is required for the equal-split estimate."}
    tiles = defaultdict(dict)
    classes = []
    for c in raw_rules["classes"]:
        name = c["name"]
        rate = raw_rules["traffic"]["company"][name]
        targets = remote if name == "Trading" else local
        directions = 2 if name in ("Calls", "Trading") else 1
        total = rate * end * directions
        for as_id in targets:
            tiles[str(as_id)][name] = {"mb": total / len(targets)}
        classes.append({"name": name, "company": c["company"], "rate_mbps": rate,
                        "directions": directions, "total_mb": total, "targets": len(targets)})
    return {"duration_s": end, "duration_source": "meter windows starting at 0 s",
            "source": "rules.json traffic.company (real Mb/s per AS)", "classes": classes,
            "sector_ases": local, "tiles": dict(tiles)}


def meter_duration(path: Path | None) -> float | None:
    """Observed meter coverage, not a guessed duration from the last diary sample."""
    if path is None:
        return None
    with open(path, newline="") as handle:
        windows = sorted({(float(r["start_s"]), float(r["end_s"])) for r in csv.DictReader(handle)})
    end = 0.0
    for start, stop in windows:
        if start > end or stop <= start:
            return None
        end = max(end, stop)
    return end if end > 0 else None


def _world_map(state: dict, world: int) -> dict:
    entry = state.get("worlds", {}).get(str(world))
    if entry is None:
        return {"seat": None, "map": []}
    neighbours = {seat["as_id"] for seat in entry.get("neighbours", [])}
    return {
        "seat": entry["seat"],
        "map": [{"as_id": seat["as_id"], "sector": seat["sector"], "slot": seat["slot"], "team": seat.get("team"),
                 "ai": bool(seat.get("ai")), "neighbour": seat["as_id"] in neighbours} for seat in entry["map"]],
    }


# ---- relationships -------------------------------------------------------------------------------

def relations(state: dict, world: int, round_number: int) -> dict[str, list[str]]:
    """Our relationship to each team in force in this world and round: {team: [relation, ...]} in RELATION_ORDER.

    Old-form agreements are [a = buyer, b = seller] over rounds [first, last]; agreement files are signed, in
    force over in_force [first, last], with links [buyer, seller, kind] by the names written in the file
    (the same reading as harness/tools/pad.py).
    """
    me = state["team"]
    found: dict[str, set[str]] = defaultdict(set)

    def add(buyer: str, seller: str, kind: str):
        if me not in (buyer, seller) or buyer == seller:
            return
        other = seller if buyer == me else buyer
        if kind.startswith("peer") or kind == "paid_peering":
            found[other].add("peer")
        elif kind.startswith("backup"):
            found[other].add("backup_provider" if buyer == me else "backup_customer")
        else:
            found[other].add("provider" if buyer == me else "customer")

    for agreement in state.get("agreements", []):
        first, last = agreement["rounds"]
        if agreement["world"] == world and first <= round_number <= last:
            add(agreement["a"], agreement["b"], agreement["kind"])
    for agreement in state.get("agreement_files", []):
        in_force = agreement.get("in_force")
        if agreement["world"] != world or agreement.get("status") != "signed" or not in_force:
            continue
        if not in_force[0] <= round_number <= in_force[1]:
            continue
        alias = dict(zip(agreement.get("parties_as_written", []), [party["team"] for party in agreement.get("parties", [])]))
        for buyer, seller, kind in agreement.get("links") or []:
            add(alias.get(buyer, buyer), alias.get(seller, seller), kind)
    return {team: [name for name in RELATION_ORDER if name in kinds] for team, kinds in found.items()}


# ---- diary ---------------------------------------------------------------------------------------

def decode_delivery(log: Path | None) -> Path | None:
    """delivery.csv for a round's log, decoded by a4_diary into the Money tab's cache; None if impossible."""
    if log is None:
        return None
    out = diary.CACHE / hashlib.sha256(Path(log).read_bytes()).hexdigest()[:16]
    if not (out / "delivery.csv").exists():
        if not diary.DECODER.exists():
            return None
        result = subprocess.run([str(diary.DECODER), "--log", str(log), "--out", str(out)], capture_output=True, text=True)
        if result.returncode != 0:
            raise ValueError(f"a4_diary failed on {log}: {result.stderr.strip()[-300:]}")
    return out / "delivery.csv"


def load_delivery(path: Path, class_names: dict[str, str]) -> tuple[dict, dict[str, int]]:
    """Final cumulative counts per (dir, remote AS or None, class): [samples, on_time, late, dropped, volume_mb].

    Rows are cumulative per (logging switch, class, dir, port, remote switch); the last row of each key is
    its total. A switch whose log share ran out stops early, so its volumes are stretched by the latest
    last t_ms over its own (sample counts are left as logged). `class_names` maps the diary's lower-case
    names to the rules' names. Returns the totals and each switch's last t_ms.
    """
    last: dict[tuple, dict] = {}
    switch_last: dict[str, int] = {}
    with open(path, newline="") as handle:
        for row in csv.DictReader(handle):
            last[(row["switch"], row["class"], row["dir"], row["port"], row["remote_switch"])] = row
            switch_last[row["switch"]] = max(switch_last.get(row["switch"], 0), int(row["t_ms"]))
    end_ms = max(switch_last.values(), default=0)
    totals: dict[tuple, list[float]] = defaultdict(lambda: [0, 0, 0, 0, 0.0])
    for row in last.values():
        if row["class"] not in class_names:
            raise ValueError(f"unknown class {row['class']!r} in {path}")
        remote = int(row["remote_as"]) if row["remote_as"] else None
        total = totals[(row["dir"], remote, class_names[row["class"]])]
        for index, column in enumerate(("samples", "on_time", "late", "dropped")):
            total[index] += int(row[column])
        own = switch_last[row["switch"]]
        total[4] += float(row["volume_mb"]) * (end_ms / own if own else 1.0)
    return dict(totals), switch_last


# ---- one round -----------------------------------------------------------------------------------

def _cell():
    return {"mb": 0.0, "on_time_mb": 0.0, "late_mb": 0.0, "lost_mb": 0.0}


def _meter_layer(readings: list[inputs.Reading], as_id: int, inbound: bool) -> dict:
    tiles: dict[str, dict[str, dict]] = defaultdict(lambda: defaultdict(_cell))
    for reading in readings:
        if (reading.dst if inbound else reading.src) != as_id:
            continue
        cell = tiles[str(reading.src if inbound else reading.dst)][reading.class_name]
        cell["mb"] += reading.mb
        cell["on_time_mb"] += reading.on_time_mb
        cell["late_mb"] += reading.late_mb
        cell["lost_mb"] += reading.lost_mb
    return tiles


def _factors(meter_mb: dict[str, float], diary_mb: dict[str, float], samples: dict[str, int], names) -> dict:
    """Per class: meter Mb / diary volume Mb, pooled over classes where a class has too few samples."""
    pooled_diary = sum(diary_mb.values())
    pooled = sum(meter_mb.values()) / pooled_diary if pooled_diary else 0.0
    out = {}
    for name in names:
        own = samples.get(name, 0) >= MIN_SAMPLES and diary_mb.get(name, 0) > 0
        out[name] = {"k": meter_mb.get(name, 0.0) / diary_mb[name] if own else pooled, "pooled": not own,
                     "samples": samples.get(name, 0), "meter_mb": meter_mb.get(name, 0.0),
                     "diary_mb": diary_mb.get(name, 0.0)}
    return out


def _diary_cell(counts: list[float], k: float) -> dict:
    samples, on_time, late, dropped, volume = counts
    mb = volume * k
    share = (lambda n: mb * n / samples) if samples else (lambda n: 0.0)
    return {"mb": mb, "on_time_mb": share(on_time), "late_mb": share(late), "lost_mb": share(dropped),
            "samples": int(samples)}


def round_traffic(files: inputs.RoundFiles, state: dict, rules: Rules, delivery_csv: Path | None) -> dict:
    statement = inputs.load_statement(files.statement)
    readings = inputs.load_readings(files.readings) or []
    as_id = statement["as_id"]
    names = list(rules.classes)
    meter_in = _meter_layer(readings, as_id, inbound=True)
    meter_out = _meter_layer(readings, as_id, inbound=False)

    def class_totals(layer):
        totals = defaultdict(float)
        for tile in layer.values():
            for name, cell in tile.items():
                totals[name] += cell["mb"]
        return totals

    notes = []
    layers = {
        "out": {"source": "readings", "by": "next hop",
                "label": "Outbound by next-hop AS (meter readings, exact Mb; on time is end to end)",
                "tiles": meter_out},
    }
    factors = None
    diary_last_ms = None
    if delivery_csv is not None:
        lower = {name.lower(): name for name in names}
        delivery, diary_last_ms = load_delivery(delivery_csv, lower)
        if len(set(diary_last_ms.values())) > 1:
            notes.append("Some switches' diaries stop early (log share full); their sampled volumes are stretched to the latest one: "
                         + ", ".join(f"switch {sw} to {ms / 1000:.1f} s" for sw, ms in sorted(diary_last_ms.items())) + ".")
        volume = lambda direction, left=None: _sum_by_class(delivery, direction, left)
        in_vol, in_n = volume("in")
        transit_vol, transit_n = volume("transit")
        out_left_vol, out_left_n = volume("out", left=True)
        meter_in_mb, meter_out_mb = class_totals(meter_in), class_totals(meter_out)
        both = lambda a, b: {name: a.get(name, 0) + b.get(name, 0) for name in names}
        factors = {
            "in": _factors(meter_in_mb, both(in_vol, transit_vol), both(in_n, transit_n), names),
            "out": _factors(meter_out_mb, both(out_left_vol, transit_vol), both(out_left_n, transit_n), names),
        }
        tiles_in: dict[str, dict] = defaultdict(dict)
        for (direction, remote, name), counts in delivery.items():
            if direction == "in":
                tiles_in[str(remote)][name] = _diary_cell(counts, factors["in"][name]["k"])
            elif direction == "out" and remote is None:
                # Never left our AS: delivered ones stayed inside (our own tile), dropped ones had a destination we cannot see.
                samples, on_time, late, dropped, vol = counts
                if samples:
                    k = factors["out"][name]["k"]
                    kept = _diary_cell([on_time + late, on_time, late, 0, vol * (on_time + late) / samples], k)
                    lost = _diary_cell([dropped, 0, 0, dropped, vol * dropped / samples], k)
                    if kept["samples"]:
                        meter_out.setdefault(str(as_id), defaultdict(_cell))[name] = kept
                    if lost["samples"]:
                        meter_out.setdefault(INSIDE, defaultdict(_cell))[name] = lost
        layers["in"] = {"source": "diary", "by": "origin",
                        "label": "Inbound by origin AS (switch-diary samples, scaled per class to the meters' inbound total)",
                        "tiles": tiles_in}
        layers["out"]["source"] = "readings+diary"
        notes.append("Inbound bars are sampled traces scaled to the meter total; few samples (n on hover) mean a rough bar.")
        if transit_vol:
            notes.append(f"Inbound leaves out transit samples (traffic we carried for others, neither end ours: "
                         f"{sum(transit_n.values())} samples). Outbound comes from the meters, which cannot tell it apart, "
                         f"so outbound bars include traffic we carried for others.")
    else:
        layers["in"] = {"source": "readings", "by": "next hop",
                        "label": "Inbound by next-hop AS (meter readings; no decoded switch diary for this round)",
                        "tiles": meter_in}
        notes.append("No decoded switch diary for this round: inbound shows the neighbour it arrived from, not its origin.")
        notes.append("Both layers come from the meters, which include traffic we carried for others (transit).")

    tier1_metered = sum(cell["mb"] for tiles in (meter_in, meter_out) for cell in tiles.get(str(TIER1_AS), {}).values())
    for layer in layers.values():
        layer["tiles"] = {key: {name: _round_cell(cell) for name, cell in tile.items()} for key, tile in layer["tiles"].items()}
    team_relations = relations(state, files.world, files.round)
    seats = {seat["as_id"]: seat.get("team") for seat in state.get("worlds", {}).get(str(files.world), {}).get("map", [])}
    return {
        "world": files.world,
        "round": files.round,
        "as_id": as_id,
        "sources": {name: layer["source"] for name, layer in layers.items()},
        "layers": layers,
        "relations": {str(seat): team_relations[team] for seat, team in seats.items() if team in team_relations},
        "factors": factors,
        "diary_last_ms": diary_last_ms,
        "log": str(files.log) if files.log else None,
        "statement": {
            "homes": statement.get("homes", {}),
            "companies": statement.get("companies", {}),
            "offered_mb": statement.get("offered_mb", {}),
            "on_time_mb": statement.get("on_time_mb", {}),
            "tier1_mb": statement.get("tier1_mb"),
            "tier1_fee": statement.get("tier1_fee"),
            "utility": statement.get("utility"),
            "paid_by": statement.get("paid_by", {}),
            "paid_to": statement.get("paid_to", {}),
        },
        "tier1_unmetered_mb": None if statement.get("tier1_mb") is None else round(statement["tier1_mb"] - tier1_metered, 3),
        "reconcile": _reconcile(layers, statement, rules),
        "notes": notes,
    }


def _sum_by_class(delivery: dict, direction: str, left: bool | None) -> tuple[dict, dict]:
    volume, samples = defaultdict(float), defaultdict(int)
    for (row_direction, remote, name), counts in delivery.items():
        if row_direction != direction or (left and remote is None):
            continue
        volume[name] += counts[4]
        samples[name] += counts[0]
    return volume, samples


def _round_cell(cell: dict) -> dict:
    return {key: (round(value, 3) if isinstance(value, float) else value) for key, value in cell.items()}


def _reconcile(layers: dict, statement: dict, rules: Rules) -> list[dict]:
    """Per class: the statement's home Mb and on-time Mb against the in + out layers summed over all tiles."""
    rows = []
    for name, rule in rules.classes.items():
        mb = sum(tile.get(name, {}).get("mb", 0.0) for layer in layers.values() for tile in layer["tiles"].values())
        on_time = sum(tile.get(name, {}).get("on_time_mb", 0.0) for layer in layers.values() for tile in layer["tiles"].values())
        offered = statement.get("offered_mb", {}).get(name, 0.0)
        home_on_time = statement.get("on_time_mb", {}).get(name, 0.0)
        rows.append({
            "class": name, "price": rule.home_price_per_mb,
            "statement_offered_mb": round(offered, 3), "statement_on_time_mb": round(home_on_time, 3),
            "layers_mb": round(mb, 3), "layers_on_time_mb": round(on_time, 3),
            "gap_mb": round(mb - offered, 3), "gap_on_time_mb": round(on_time - home_on_time, 3),
            "gap_dollars": round((on_time - home_on_time) * rule.home_price_per_mb, 2),
        })
    return rows
