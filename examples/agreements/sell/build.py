#!/usr/bin/env python3
"""Generate the files JalebiStreet offers each neighbour: peering, transit, cache access.

Reads runs/state.json (the saved read-API state) and rules.json; sends nothing.
Each file becomes a crate <name>/ whose lib.rs fills in the deal and includes
one of the shared rules here (peer.rs, transit.rs, cache.rs). Rerun after a
state refresh:

    python3 examples/agreements/sell/build.py [--only w2] [--no-build]

Outputs submission/sell/w<N>/<name>.wasm, <name>.rs (deal + rule in one file,
to attach on the website), submission/sell/SHA256SUMS and README.md.
A person uploads; in every file JalebiStreet can only be paid, never pay.
"""
import argparse
import hashlib
import json
import math
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT))
from tools.sell_list import caches, relations  # noqa: E402

CACHE_PRICE = "0.75"
# Transit tiers [user, 2026-11-30]: near (no routes we buy across the ring) and full (all of them).
# The switch gives a buyer a provider's routes only if the buyer pays at least that provider's cost (PAID_PROVIDERS).
TIERS = {"near": ("0.50", 100), "full": ("0.90", 300)}
# Full-tier price per world [user, 2026-11-30]: W1 at our cost from Network Champions ($0.80), so the gain is the
# $0.30 over near on local traffic; W2 likewise at our cost from 123455 ($0.85).
FULL_PRICE = {1: "0.80", 2: "0.85"}
# Caps raised [user, 2026-11-30 ~15:00 CT]: $100 near binds on cache traffic alone. Teams already messaged at the
# old caps keep them, so their files match what they were told.
CAPS = {"near": 250, "full": 400}
OLD_CAPS = {"123455", "Anycast Badgers", "Anycast Owls"}
# Per-file caps [user, 2026-12-02 21:30 CT]: Bmobile declined #1540 and asked for cache access at $75; we offer
# near transit capped at last round's $125 bill, or cache access capped at $85.
CAP_OVERRIDE = {(4, "Bmobile", "near"): 125, (4, "Bmobile", "cache_access"): 85}
# Negotiated free allowances [user, 2026-11-30 21:19 CT]: Bmobile asked for 160 Mb free in W4.
FREE_OVERRIDE = {(4, "Bmobile"): 160}
# Mb a round that plain peering already carries between us (Round 3/4 readings), free under transit.
FREE_MB = {"adjacent": 80, "sector-mate": 160, "cross-ring": 40}  # cross-ring: ~30 Mb in Round 4 (W3 123455, W4 LAN Lords)
# Teams that own a link across the ring (runs/r4 world-map pages, Round 4): they reach across themselves,
# so the full tier (our cross-ring routes) is not offered to them.
OWN_CROSS_RING = {(1, "123455"), (2, "GPT 1"), (3, "Lucky Comets"), (3, "Stray Otters"), (3, "123455"), (4, "123455"), (4, "LAN Lords")}
# Providers whose routes we never resell (user decision 2026-11-19: RedBull's microwave link is overloaded).
NO_RESALE = {2: ("RedBull",)}
# Far ASes we routed through a cross-ring provider in the Round 3 replay (runs/replay-w2-r3.simlog).
# Open files the user says to treat as signed (2026-11-19 evening): W1 transit bought from Network Champions.
ASSUME_SIGNED = {(1, "Network Champions")}
FAR_ASES = {(2, "123455"): "19, 20, 21, 23, 24"}
ROUND_S = 10
# Transit billed on on-time Mb only [user, 2026-11-30 21:09 CT]: promised in chat to Packet Lanterns (W2 near transit).
ON_TIME = {(2, "Packet Lanterns")}


def slug(team):
    return re.sub(r"[^a-z0-9]+", "_", team.lower()).strip("_")


def and_list(words):
    words = list(words)
    return words[0] if len(words) == 1 else ", ".join(words[:-1]) + " and " + words[-1]


def traffic(rules):
    t, w = rules["traffic"], rules["world"]
    homes = sum(t["homes_to_other_sectors"].values()) * ROUND_S               # one way, to all other sectors
    adjacent = homes / 2 / (2 * w["ases_per_sector"]) * 2                     # both ways, one adjacent AS
    c = t["company"]
    mate = ((c["Web"] + c["Video"] + c["Calls"]) / w["ases_per_sector"] + c["Calls"] / w["ases_per_sector"]) * ROUND_S * 2
    share = rules["hardware"]["shared_cache"]["share"]
    one = sum(t["external"].values()) * ROUND_S * share
    return dict(adjacent=adjacent, mate=mate, one=one, two=one * (2 - share), fee=rules["tier1_fee_per_mb"])


def plan(state, rules):
    me, nxt, n = state["team"], state["next_round"]["n"], rules["world"]["ixps"]
    tr = traffic(rules)
    files, skipped = [], []
    for wid, world in sorted(state["worlds"].items(), key=lambda kv: int(kv[0])):
        w, s = int(wid), world["seat"]["sector"]
        sector_of = {m["team"]: m["sector"] for m in world["map"]}
        ai = {m["team"] for m in world["map"] if m.get("ai")}
        rel = relations(state, wid, me, nxt)
        cache = caches(state, wid, me, world, n)
        live_with = lambda t, rows: (w, t) in ASSUME_SIGNED or any(not r["state"].startswith("open") for r in rows)
        across = lambda t: sector_of.get(t) not in (s, (s - 1) % n, (s + 1) % n)
        far = sorted(t for t, rows in rel.items() if across(t) and live_with(t, rows)
                     and any(r["role"] == "we buy" for r in rows))
        far_peers = sorted(t for t, rows in rel.items() if across(t) and live_with(t, rows) and t not in far)
        # Networks whose routes a transit customer gets from us: every team we hold a live agreement with,
        # except providers whose routes we never resell.
        reach = sorted((t for t, rows in rel.items() if t not in NO_RESALE.get(w, ())
                        and live_with(t, rows)), key=str.lower)
        for nb in world["neighbours"]:
            team, sec = nb["team"], nb["sector"]
            where = "sector-mate" if sec == s else "adjacent" if sec in ((s - 1) % n, (s + 1) % n) else "cross-ring"
            have = rel.get(team, [])
            live = [r for r in have if not r["state"].startswith("open")]
            buying = [r for r in have if r["role"] == "we buy"]
            base = dict(world=w, team=team, as_id=nb["as_id"], where=where, me=me, tr=tr, as_of=state["as_of"][:10])
            common = ["AI seat: acts after results, not before tonight's cutoff"] if team in ai else []
            if buying:
                skipped.append((w, team, "all", f"we buy transit from them or hold an open buy offer (#{buying[0]['id']})"))
                continue
            served = sorted(i for i, parties in cache.items() if team in parties)
            # transit: both tiers, to adjacent teams and sector-mates [user, 2026-11-30]
            if where in FREE_MB:
                flags = list(common)
                for r in live:
                    if r["role"] == "we sell":
                        flags.append(f"already buys at ${r['price']:.2f}: send only after #{r['id']}'s renewal is declined, or both bill the same bytes")
                flags.append("sign one transit file at most; transit includes the cache, so not with cache access either")
                resold = [t for t in far if t not in NO_RESALE.get(w, ())]
                for tier, (price, cap) in TIERS.items():
                    if tier == "full" and (not resold or (w, team) in OWN_CROSS_RING):
                        continue  # no routes across the ring to resell in this world: the full tier would only cost more
                    if tier == "full":
                        price = FULL_PRICE.get(w, price)
                    if team not in OLD_CAPS:
                        cap = CAPS[tier]
                    cap = CAP_OVERRIDE.get((w, team, tier), cap)
                    files.append(dict(base, kind="transit", tier=tier, name=f"w{w}_{slug(team)}_{tier}_transit", price=price,
                                      cap=cap, free_mb=FREE_OVERRIDE.get((w, team), FREE_MB[where]), served=served, on_time=(w, team) in ON_TIME,
                                      far=resold if tier == "full" else [], buys_far=bool(resold),
                                      reach=[t for t in reach if t != team], far_peers=far_peers, flags=flags))
            else:
                skipped.append((w, team, "transit", "cross-ring neighbour: transit only to our sector and adjacent sectors"))
            # free peering, to every neighbour with no live peer file [user, 2026-11-30]. Never on top of transit
            # either way: a peer file flips the label to peer and both files see the same bytes (round-decisions.md).
            if not any(r["role"] in ("peer", "we sell", "we buy") for r in have):
                files.append(dict(base, kind="peer", name=f"w{w}_{slug(team)}_peer", price="0", cap=0, served=[], flags=list(common)))
            # cache access
            if served:
                max_mb = round(tr["one"] if len(served) == 1 else tr["two"])
                files.append(dict(base, kind="cache_access", name=f"w{w}_{slug(team)}_cache_access", price=CACHE_PRICE,
                                  cap=CAP_OVERRIDE.get((w, team, "cache_access"), math.ceil(float(CACHE_PRICE) * max_mb)), served=served, max_mb=max_mb,
                                  flags=common + (["sign this or transit, not both"] if where in FREE_MB else []) + [
                                                  "peer link: the switch can gate it only by an AS-number list"]))
    order = lambda f: (0 if (f["world"] == 2 and f["kind"] == "transit") else 1 if f["kind"] == "cache_access" else 2,
                       f["world"], f["name"])
    return sorted(files, key=order), skipped


def ixps(served):
    return and_list(f"IXP {i}" for i in served)


def reads(f):
    t, me, tr = f["team"], f["me"], f["tr"]
    ending = "1 round, then renews unless either side declines."
    mb = tr["mate"] if f["where"] == "sector-mate" else tr["adjacent"]
    basis = "same-sector company traffic" if f["where"] == "sector-mate" else "homes in adjacent sectors"
    fee = mb * tr["fee"]
    fee = f"{fee:.0f}" if fee == int(fee) else f"{fee:.2f}"
    worth = (f"Estimate from rules.json rates ({basis}): about {mb:.0f} Mb a round between {t} and {me}'s customers; "
             f"over the Tier-1 instead, the fee on it is ${fee} (${tr['fee']:.2f}/Mb).")
    if f["kind"] == "peer":
        lines = [f"{t} and {me} peer: each carries traffic to the other's customers.", worth,
                 f"No payment either way. {ending}"]
    elif f["kind"] == "transit":
        full = f["tier"] == "full"
        lines = [f"{t} buys {'full' if full else 'near'} transit from {me}. At most ${f['cap']} a round. {ending}",
                 *([f"{t} pays {me} ${f['price']} per Mb crossing between them that arrives on time, either way, every class, above {f['free_mb']} Mb a round.",
                    f"Late or lost Mb are not billed. The free {f['free_mb']} on-time Mb is about what plain peering between them already carries. No refund."]
                   if f.get("on_time") else
                   [f"{t} pays {me} ${f['price']} per Mb crossing between them, either way, every class, above {f['free_mb']} Mb a round, which stays free.",
                    f"The free {f['free_mb']} Mb is about what plain peering between them already carries. No refund; link outages do not change the bill."])]
        if f["served"]:
            lines.append(f"Includes {me}'s shared cache at {ixps(f['served'])}: its traffic to {t}'s homes counts as Mb crossing, at this price.")
        if f["reach"]:
            lines.append(f"As of {f['as_of']}, {me} holds agreements in this world with {len(f['reach'])} other networks and announces their routes to {t}.")
        lines.append(f"Includes the routes {me} buys across the ring." if full and f["far"]
                     else "Full tier: also the routes it buys across the ring." if full
                     else f"Near tier: not the routes {me} buys across the ring." if f["buys_far"] else f"{me} buys no routes across the ring in this world.")
    else:
        lines = [f"Cache access to {me}'s shared cache at {ixps(f['served'])}, stacked on top of the peering between {t} and {me}, which stays as it is.",
                 f"{me}'s switch sends traffic from the cache's addresses to {t}'s homes only while this file is in force. Without it, none is sent; other traffic is unaffected.",
                 f"{t} pays {me} ${f['price']} per Mb for cache_mb ({f['max_mb']} Mb), the traffic the cache is expected to serve {t}'s homes each round,",
                 f"times the share of {me}'s Web and Video to {t} that arrived on time that round (the meter does not mark cache traffic). Nothing sent, nothing owed.",
                 f"Estimates from rules.json traffic rates. One cache: about {tr['one']:.0f} Mb a round, ${tr['one'] * tr['fee']:.0f} at "
                 f"the Tier-1's ${tr['fee']:.2f}/Mb. Two caches: about {tr['two']:.0f} Mb a round, ${tr['two'] * tr['fee']:.0f}. This file: {'one cache' if len(f['served']) == 1 else 'two caches'}.",
                 *(["A team signs this or the transit file, not both: the transit file already includes cache access."]
                   if f["where"] == "adjacent" else []),
                 f"At most ${f['cap']} a round. {ending}"]
    for line in lines:
        assert 0 < len(line) <= 200, (len(line), line)
        assert '"' not in line and "\\" not in line and "\t" not in line and "\n" not in line, line
    assert 1 <= len(lines) <= 8, (f["name"], len(lines))
    return lines


RULE = {"peer": "peer.rs", "transit": "transit.rs", "cache_access": "cache.rs"}


def rule(f):
    return "transit_ontime.rs" if f["kind"] == "transit" and f.get("on_time") else RULE[f["kind"]]


def lib_rs(f, inline=False):
    q = lambda s: f'"{s}"'
    kind = "transit" if f["kind"] == "transit" else "peer"
    terms = {"peer": "", "transit": f'("price", "$/Mb", {f["price"]}), ("free_mb", "Mb", {f.get("free_mb", 0)})',
             "cache_access": f'("price", "$/Mb", {f["price"]}), ("cache_mb", "Mb", {f.get("max_mb", 0)})'}[f["kind"]]
    lines = "".join(f"        {q(r)},\n" for r in reads(f))
    rule_text = (HERE / rule(f)).read_text() if inline else f'include!("../../{rule(f)}");\n'
    return f"""//! Generated by examples/agreements/sell/build.py: edit there, not here.
//! World {f["world"]}: {f["team"]} (party 0) and {f["me"]} (party 1), {f["kind"].replace("_", " ")}.
//! The payment rule is {rule(f)}, shared by every file of this kind{" (inlined below)" if inline else ""}.

{rule_text}
switch_program_sdk::agreement_program! {{
    settle: settle,
    world: {f["world"]},
    parties: [{q(f["team"])}, {q(f["me"])}],
    links: [({q(f["team"])}, {q(f["me"])}, {q(kind)})],
    cap: {f["cap"]},
    rounds: 1,
    terms: [{terms}],
    reads: [
{lines}    ],
}}
"""


def cargo_toml(package):
    return f"""[workspace]

[package]
name = "{package}"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
switch_program_sdk = {{ path = "../../../../switch_program_sdk" }}

[profile.release]
opt-level = "s"
lto = true
strip = true
"""


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    if not path.exists() or path.read_text() != text:
        path.write_text(text)


def readme(state, files, skipped):
    out = ["# Files to offer each neighbour", "",
           f"Generated by `examples/agreements/sell/build.py` from the state read {state.get('as_of')}. "
           "Nothing here has been uploaded: a person uploads a `.wasm` (and attaches its `.rs`) on the website.",
           "In every file JalebiStreet can only be paid. All run 1 round, then renew unless either side declines.", "",
           "| World | Team | AS | Where | File | Kind | Price | Cap | Flags |", "|---|---|---|---|---|---|---|---|---|"]
    for f in sorted(files, key=lambda f: (f["world"], f["as_id"], f["kind"])):
        price = "free" if f["kind"] == "peer" else f"${f['price']}/Mb" + (f" up to {f['max_mb']} Mb" if f["kind"] == "cache_access" else "")
        out.append(f"| {f['world']} | {f['team']} | {f['as_id']} | {f['where']} | `w{f['world']}/{f['name']}.wasm` | "
                   f"{f['kind'].replace('_', ' ')} | {price} | ${f['cap']} | {'; '.join(f['flags'])} |")
    out += ["", "## Not built", "", "| World | Team | What | Why |", "|---|---|---|---|"]
    out += [f"| {w} | {team} | {what} | {why} |" for w, team, what, why in skipped]
    return "\n".join(out) + "\n"


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--state", type=Path, default=ROOT / "runs/state.json")
    p.add_argument("--only", help="build only names starting with this, e.g. w2")
    p.add_argument("--no-build", action="store_true")
    a = p.parse_args()
    state, rules = json.loads(a.state.read_text()), json.loads((ROOT / "rules.json").read_text())
    files, skipped = plan(state, rules)
    lock = (HERE / "Cargo.lock.template").read_text()
    template = 'name = "sell_TEMPLATE"'
    assert lock.count(template) == 1
    dest = ROOT / "submission/sell"
    dest.mkdir(parents=True, exist_ok=True)
    for f in files:
        if a.only and not f["name"].startswith(a.only):
            continue
        package, crate = f"sell_{f['name']}", HERE / f["name"]
        write(crate / "Cargo.toml", cargo_toml(package))
        write(crate / "Cargo.lock", lock.replace(template, f'name = "{package}"'))
        write(crate / "src/lib.rs", lib_rs(f))
        if a.no_build:
            continue
        subprocess.run(["cargo", "build", "--offline", "--locked", "--release", "--quiet",
                        "--target", "wasm32-unknown-unknown", "--manifest-path", str(crate / "Cargo.toml"),
                        "--target-dir", str(HERE / "target")], check=True)
        out = dest / f"w{f['world']}" / f"{f['name']}.wasm"
        out.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(HERE / "target/wasm32-unknown-unknown/release" / f"{package}.wasm", out)
        write(out.with_suffix(".rs"), lib_rs(f, inline=True))
        print(out.relative_to(ROOT), flush=True)
    built = sorted(dest.glob("w*/*.wasm"))
    (dest / "SHA256SUMS").write_text("".join(f"{hashlib.sha256(b.read_bytes()).hexdigest()}  {b.relative_to(dest)}\n" for b in built))
    (dest / "README.md").write_text(readme(state, files, skipped))
    print(f"{len(built)} files in {dest.relative_to(ROOT)}; planned {len(files)}, skipped {len(skipped)}")


if __name__ == "__main__":
    main()
