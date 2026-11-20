#!/usr/bin/env python3
"""Generate backup-transit files with every sector-mate on the other pass, both directions.

Reads runs/state.json (the saved read-API state), rules.json and other teams'
hardware; sends nothing. Their hardware comes from the Worlds pages a person
saved from the website into runs/r<next round>/ (one .html per world), or,
for a world with no saved page, from their_hardware.json typed in by hand.
For a new round: refresh the state (`python3 tools/money/fetch.py --out runs`),
have a person save the four Worlds pages into runs/r<N>/, rerun:

    python3 examples/agreements/backup_offers/build.py [--only w2] [--no-build]

Outputs submission/backup/w<N>/<name>.wasm and <name>.rs (deal + rule in one
file, to attach on the website), SHA256SUMS and README.md. A person uploads.

Terms (team decision 2026-11-19): per on-time Mb by class, nothing for late or
lost Mb in either direction, no standby fee. We sell at SELL. We buy at BUY,
plus half the gap to SELL for each of second cable / repair crew the seller
has, so a seller with both is paid what we charge.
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
from tools.sell_list import relations  # noqa: E402

CLASSES = ["Web", "Video", "Calls", "Trading"]
SELL = dict(Web=0.80, Video=0.80, Calls=20.0, Trading=5.0)   # $/on-time Mb we charge
BUY = dict(Web=0.60, Video=0.60, Calls=15.0, Trading=4.0)    # $/on-time Mb we pay a seller with neither item
ITEMS = dict(second_cable="a second cable on its crossing", repair_crew="a repair crew")
BUY_CAP, SELL_CAP = 200, 100                                  # most the buyer pays in a round, $
ROUNDS = 1

# For the one "stands to make" line. Not printed in any file beyond the total.
# Traffic a backup carries between one AS's towns, real Mb/s (a4-notes/backup-transit.md, section 1).
CARRIED_MB_S = dict(Web=6.3, Video=16.9, Calls=0.8, Trading=0.3)
# What a buyer's customers pay it per carried Mb: home prices; Calls averaged ($35 home, a third earns no home pay).
BUYER_INCOME = dict(Web=1.0, Video=1.0, Calls=25.0, Trading=0.0)
PASS_DOWN_S = 2.7                                             # Round-3-update-agent-pickup.md, section 1


def slug(team):
    return re.sub(r"[^a-z0-9]+", "_", team.lower()).strip("_")


def money(x):
    return f"${x:.2f}" if x != int(x) else f"${int(x)}"


def and_list(words):
    words = list(words)
    return words[0] if len(words) == 1 else ", ".join(words[:-1]) + " and " + words[-1]


def our_items(world, next_round):
    """Items of ITEMS that are in effect for us in the next round."""
    have = set()
    for h in world.get("hardware", []):
        m = re.match(r"from Round (\d+)", h.get("state", ""))
        if h["key"] in ITEMS and (h["state"].startswith("installed") or (m and int(m.group(1)) <= next_round)):
            have.add(h["key"])
    return [k for k in ITEMS if k in have]


def saved_pages(folder, next_round):
    """{world: {team: [items]}} from Worlds pages a person saved (their embedded mapdata JSON)."""
    out = {}
    for page in sorted(Path(folder).glob("*.html")):
        m = re.search(r'<script type="application/json" id="mapdata">(.*?)</script>', page.read_text(encoding="utf-8"), re.S)
        if not m:
            continue
        d = json.loads(m.group(1))
        name = {s["as_id"]: s["name"] for s in d["seats"]}
        teams = out.setdefault(str(d["world"]), {n: [] for n in name.values() if n})
        for h in d["hardware"]:
            if h["key"] in ITEMS and h.get("since", 0) <= next_round and name.get(h["as_id"]):
                teams[name[h["as_id"]]].append(h["key"])
    return out


def buy_prices(their_items):
    step = min(len(their_items), 2) / 2
    return {c: round(BUY[c] + (SELL[c] - BUY[c]) * step, 2) for c in CLASSES}


def down_s(items, rules):
    return PASS_DOWN_S * (rules["hardware"]["repair_crew"]["outage_factor"] if "repair_crew" in items else 1)


def plan(state, rules, theirs):
    me, nxt = state["team"], state["next_round"]["n"]
    files, skipped = [], []
    for wid, world in sorted(state["worlds"].items(), key=lambda kv: int(kv[0])):
        w, seat = int(wid), world["seat"]
        ours = our_items(world, nxt)
        rel = relations(state, wid, me, nxt)
        for m in sorted(world["map"], key=lambda m: m["as_id"]):
            if m["sector"] != seat["sector"] or m["as_id"] == seat["as_id"]:
                continue
            team = m["team"]
            if team is None:
                skipped.append((w, f"AS{m['as_id']}", "seat run by the course with the starter: nobody to sign"))
                continue
            if m["slot"] // 2 == seat["slot"] // 2:
                skipped.append((w, team, "pass-mate: its crossing fails with ours in a pass failure"))
                continue
            known = theirs.get(wid, {}).get(team)
            items = [k for k in ITEMS if k in (known or [])]
            flags = (["AI seat: acts after results, not before the cutoff"] if m.get("ai") else []) + \
                    (["their hardware not checked (no saved Worlds page, not in their_hardware.json): priced as having neither item"] if known is None else [])
            live = [r for r in rel.get(team, []) if "backup" in r["role"]]
            base = dict(world=w, team=team, as_id=m["as_id"], me=me, their_items=items, our_items=ours)
            for buy in (True, False):
                role = "we buy backup" if buy else "we sell backup"
                dup = [f"#{r['id']} ({r['state']})" for r in live if r["role"] == role]
                if dup:  # team decision 2026-11-19: leave a file that is in term or renewing alone
                    skipped.append((w, team, f"{role}: {and_list(dup)} already covers the next round"))
                    continue
                prices = buy_prices(items) if buy else dict(SELL)
                secs = down_s(ours if buy else items, rules)       # the buyer's pass, the buyer's repair crew
                rate = prices if buy else BUYER_INCOME
                # team decision 2026-11-19: a buyer with a repair crew is down half as long, so its cap is half
                cap = BUY_CAP if buy else round(SELL_CAP * secs / PASS_DOWN_S)
                paid = sum(CARRIED_MB_S[c] * secs * prices[c] for c in CLASSES)
                est = min(sum(CARRIED_MB_S[c] * secs * rate[c] for c in CLASSES), cap if buy else math.inf)
                files.append(dict(base, buy=buy, prices=prices, cap=cap, secs=secs, est=round(est), paid=min(paid, cap),
                                  name=f"w{w}_jal_buys_from_{slug(team)}" if buy else f"w{w}_{slug(team)}_buys_from_jal",
                                  flags=flags))
    return files, skipped


def reads(f):
    t, me = f["team"], f["me"]
    buyer, seller = (me, t) if f["buy"] else (t, me)
    p = f["prices"]
    lines = [f"{buyer} buys backup transit from {seller}, between {buyer}'s own two towns."]
    if not f["buy"] and f["our_items"]:
        lines.append(f"{me} has {and_list(ITEMS[k] for k in f['our_items'])} in this world.")
    lines += [f"{buyer} pays per Mb of its own traffic {seller} carried between its towns that arrived on time: "
              + ", ".join(f"{c} {money(p[c])}" for c in CLASSES) + ".",
              "No standby fee. Mb that arrive late or are lost are not paid for, and nothing is paid back for them.",
              f"{buyer} pays at most ${f['cap']} a round. {ROUNDS} round, then renews unless either side declines."]
    if not f["buy"]:  # team decision 2026-11-19: no estimate in buy files, the amount is small
        lines.insert(-1, f"Estimate: {t} makes about ${f['est']} from its customers when its crossing is down for {f['secs']:g} s.")
    for line in lines:
        assert 0 < len(line) <= 200, (len(line), line)
        assert '"' not in line and "\\" not in line and "\t" not in line and "\n" not in line, line
    assert 1 <= len(lines) <= 8, (f["name"], len(lines))
    return lines


def lib_rs(f, inline=False):
    q = lambda s: f'"{s}"'
    buyer, seller = (f["me"], f["team"]) if f["buy"] else (f["team"], f["me"])
    terms = ", ".join(f'("price_{c.lower()}", "$/Mb", {f["prices"][c]:.2f})' for c in CLASSES)
    lines = "".join(f"        {q(r)},\n" for r in reads(f))
    rule = (HERE / "backup.rs").read_text() if inline else 'include!("../../backup.rs");\n'
    return f"""//! Generated by examples/agreements/backup_offers/build.py: edit there, not here.
//! World {f["world"]}: {buyer} (party 0) buys backup transit from {seller} (party 1).
//! The payment rule is backup.rs, shared by every file here{" (inlined below)" if inline else ""}.

{rule}
switch_program_sdk::agreement_program! {{
    settle: settle,
    world: {f["world"]},
    parties: [{q(buyer)}, {q(seller)}],
    links: [({q(buyer)}, {q(seller)}, "backup")],
    cap: {f["cap"]},
    rounds: {ROUNDS},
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
    out = ["# Backup transit files, both directions", "",
           f"Generated by `examples/agreements/backup_offers/build.py` from the state read {state.get('as_of')}, for Round "
           f"{state['next_round']['n']}. Nothing here has been uploaded: a person uploads a `.wasm` (and attaches its `.rs`) on the website.",
           "Internal: do not send this page. Pay per on-time Mb only; late and lost Mb cost nobody anything; no standby fee.",
           "Both directions with one team may not both take effect: the kit honours only the first backup link per pair, "
           "and the fix in the live game is unverified.", "",
           "| World | Team | AS | File | Web / Video / Calls / Trading | Cap | Their items | Shown estimate | We pay or earn per pass hit | Flags |",
           "|---|---|---|---|---|---|---|---|---|---|"]
    for f in files:
        p = " / ".join(money(f["prices"][c]) for c in CLASSES)
        out.append(f"| {f['world']} | {f['team']} | {f['as_id']} | `w{f['world']}/{f['name']}.wasm` | {p} | ${f['cap']} | "
                   f"{', '.join(f['their_items']) or 'none'} | {'none' if f['buy'] else '$%d at %g s' % (f['est'], f['secs'])} | "
                   f"{'pay' if f['buy'] else 'earn'} ${f['paid']:.0f} | {'; '.join(f['flags'])} |")
    out += ["", "## Not built", "", "| World | Team | Why |", "|---|---|---|"]
    out += [f"| {w} | {team} | {why} |" for w, team, why in skipped]
    return "\n".join(out) + "\n"


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--state", type=Path, default=ROOT / "runs/state.json")
    p.add_argument("--hardware", type=Path, default=HERE / "their_hardware.json")
    p.add_argument("--pages", type=Path, help="folder of saved Worlds pages (default runs/r<next round>)")
    p.add_argument("--only", help="build only names starting with this, e.g. w2")
    p.add_argument("--no-build", action="store_true")
    a = p.parse_args()
    state, rules = json.loads(a.state.read_text()), json.loads((ROOT / "rules.json").read_text())
    theirs = json.loads(a.hardware.read_text())
    pages = saved_pages(a.pages or ROOT / f"runs/r{state['next_round']['n']}", state["next_round"]["n"])
    theirs.update(pages)
    print(f"their hardware: saved Worlds pages for world(s) {', '.join(sorted(pages)) or 'none'}; the rest from {a.hardware.name}")
    files, skipped = plan(state, rules, theirs)
    lock = (HERE.parent / "sell/Cargo.lock.template").read_text()
    template = 'name = "sell_TEMPLATE"'
    assert lock.count(template) == 1
    dest = ROOT / "submission/backup"
    if not a.only and not a.no_build and dest.exists():
        for old in list(dest.glob("w*/*.wasm")) + list(dest.glob("w*/*.rs")):
            old.unlink()
    for f in files:
        if a.only and not f["name"].startswith(a.only):
            continue
        package, crate = f"backup_{f['name']}", HERE / f["name"]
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
    dest.mkdir(parents=True, exist_ok=True)
    built = sorted(dest.glob("w*/*.wasm"))
    (dest / "SHA256SUMS").write_text("".join(f"{hashlib.sha256(b.read_bytes()).hexdigest()}  {b.relative_to(dest)}\n" for b in built))
    (dest / "README.md").write_text(readme(state, files, skipped))
    print(f"{len(built)} files in {dest.relative_to(ROOT)}; planned {len(files)}, skipped {len(skipped)}")


if __name__ == "__main__":
    main()
