#!/usr/bin/env python3
"""W1 microwave queueing, measured offline: off vs equal vs price.

Builds a copy of the full ring with AS5's link across the ring (hub 52 at
IXP 2 to switch 55 at IXP 6; 50 Mb/s x mb_scale 0.1 = 5 simulated Mb/s,
12 ms) and transit agreements with every W1 microwave customer (every other
AS on the starter), runs our switch as AS5 in each mode with a replay, and
reads the replay: every Web/Video packet offered to the link (sent on it, or
refused at its sending port), by far-side AS (the destination leaving hub
52, the source leaving switch 55), and what became of it end to end.

    make practice-programs
    cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_traffic
    for m in equal price; do A4_MW_QUEUEING=$m cargo build --locked --release \\
      --target wasm32-unknown-unknown --manifest-path examples/a4_switch/Cargo.toml \\
      --target-dir examples/a4_switch/target/mw-$m; done
    python3 examples/a4_switch/microwave_bench.py [--capacity 5] [--until-ms 5000]

Meter readings are no use here: most of a far customer's traffic with AS5 is
AS5 carrying it to another far customer inside switch 55, never on the link.
"On time" is delivery within the class target (Web 200 ms, Video 400 ms),
timed from the packet's first switch (the access hop is not counted).
Output under examples/a4_switch/target/microwave_bench/.
"""
import argparse
import json
from collections import defaultdict
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "examples/a4_switch/target/microwave_bench"
SIM = ROOT / "target/release/competitive_net_sim"
TRAFFIC = ROOT / "tools/a4_replay/target/release/a4_traffic"
PROGRAMS = {
    "off": ROOT / "submission/switch.wasm",
    "equal": ROOT / "examples/a4_switch/target/mw-equal/wasm32-unknown-unknown/release/a4_switch.wasm",
    "price": ROOT / "examples/a4_switch/target/mw-price/wasm32-unknown-unknown/release/a4_switch.wasm",
}
TRANSIT = ROOT / "examples/agreements/transit/target/wasm32-unknown-unknown/release/agreement_transit.wasm"
FAR = {21: 0.70, 22: 0.70, 23: 0.70, 24: 0.70, 25: 0.70, 26: 0.70, 28: 0.20}
NEAR = {1: 0.70, 2: 0.70, 4: 0.70, 7: 0.70, 9: 0.70, 10: 0.70, 11: 0.70, 12: 0.70}
FAR_HUBS = [212, 222, 232, 242, 251, 261, 271, 281]
# Third octet of an address block -> class (1 Web, 2 Video); others ignored.
CLASS = {1: 1, 129: 1, 17: 1, 2: 2, 130: 2, 18: 2}
TARGET_NS = {1: 200_000_000, 2: 400_000_000}


def world(capacity):
    text = (ROOT / "worlds/practice/full.toml").read_text().replace('"../../examples/', f'"{ROOT}/examples/')
    text += '\n[[switch]]\nid = 55\nas_id = 5\n'
    text += f'\n[[link]]\na = 52\nb = 55\ncapacity_mbps = {capacity}\nlatency_us = 12000\n'
    for hub in FAR_HUBS:
        text += f'\n[[link]]\na = 55\nb = {hub}\ncapacity_mbps = 20\nlatency_us = 1000\n'
    for buyer, price in {**FAR, **NEAR}.items():
        text += (f'\n[[a4.agreement]]\nparties = [{buyer}, 5]\nlinks = [[{buyer}, 5, "transit"]]\n'
                 f'program = "{TRANSIT}"\nterms = {{ price = {price} }}\ncaps = [100000, 100000]\n')
    return text


def asn(ip):
    return (ip >> 16) & 0xFF


def klass(src, dst):
    return CLASS.get((src >> 8) & 0xFF) or CLASS.get((dst >> 8) & 0xFF)


def analyse(jsonl):
    """Per (direction, far AS): offered, delivered, on-time Mb of Web+Video on the link."""
    link, first, at_mw, flows = None, {}, {}, {}
    stats = defaultdict(lambda: defaultdict(float))
    span = 0
    with open(jsonl) as f:
        for line in f:
            row = json.loads(line)
            if "summary" in row:
                continue
            span = max(span, row["at_ns"])
            kind, body = next(iter(row["event"].items()))
            if kind == "PacketIngress":
                p = body["packet"]
                first.setdefault(p["id"], row["at_ns"])
                if body["switch"] in (52, 55):
                    flows[p["id"]] = (body["switch"], p["ip_src"], p["ip_dst"], p["size_bytes"])
            elif kind == "LinkAdded":
                if {body["a"].get("Switch"), body["b"].get("Switch")} == {52, 55}:
                    link = body["id"]
            elif kind == "PacketEgress" and body["link"] == link and body["packet_id"] in flows:
                at_mw[body["packet_id"]] = flows.pop(body["packet_id"])
            elif kind == "PacketDropped" and body["packet_id"] in flows:
                sw, s, d, size = flows.pop(body["packet_id"])
                if body["at"].get("Switch") != sw or body["reason"] != "QueueFull":
                    continue
                far, near = (asn(d), asn(s)) if sw == 52 else (asn(s), asn(d))
                # Refused at the link's sending port: the far side must be across it.
                if far in FAR and near not in FAR and klass(s, d):
                    stats[(sw, far)]["offered"] += size * 8 / 1e6
                    stats[(sw, far)]["refused"] += size * 8 / 1e6
            elif kind == "PacketDelivered" and body["packet_id"] in at_mw:
                sw, s, d, size = at_mw.pop(body["packet_id"])
                c = klass(s, d)
                if not c:
                    continue
                far = asn(d) if sw == 52 else asn(s)
                st = stats[(sw, far)]
                st["offered"] += size * 8 / 1e6
                st["delivered"] += size * 8 / 1e6
                if row["at_ns"] - first[body["packet_id"]] <= TARGET_NS[c]:
                    st["on_time"] += size * 8 / 1e6
    # Sent on the link but never delivered (dropped later, or still in flight).
    for pid, (sw, s, d, size) in at_mw.items():
        if klass(s, d):
            far = asn(d) if sw == 52 else asn(s)
            stats[(sw, far)]["offered"] += size * 8 / 1e6
    return stats, span / 1e9


def run(path, mode, until_ms):
    stem = OUT / mode
    cmd = [str(SIM), "run-a4", str(path), "--program", str(PROGRAMS[mode]), "--as", "5",
           "--until-ms", str(until_ms), "--json", f"{stem}.json", "--log", f"{stem}.simlog"]
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, timeout=900)
    (OUT / f"{mode}.log").write_text(r.stdout + r.stderr)
    if r.returncode or "; 0 programs stopped" not in r.stdout:
        raise RuntimeError(f"{mode}: see {OUT / mode}.log")
    subprocess.run([str(TRAFFIC), "--replay", f"{stem}.simlog", "--out", f"{stem}.jsonl"],
                   check=True, capture_output=True, timeout=900)
    row = next(x for x in json.loads(Path(f"{stem}.json").read_text()) if x["as_id"] == 5)
    stats, secs = analyse(f"{stem}.jsonl")
    Path(f"{stem}.simlog").unlink()
    Path(f"{stem}.jsonl").unlink()
    return row, stats, secs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--capacity", type=int, default=5)
    ap.add_argument("--until-ms", type=int, default=5000)
    a = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / "world.toml"
    path.write_text(world(a.capacity))
    print(f"microwave {a.capacity} simulated Mb/s each way ({a.capacity * 10} real), {a.until_ms} ms run. "
          "Web+Video offered to the link, by far AS, simulated Mb/s")
    summary = {}
    for mode in PROGRAMS:
        row, stats, secs = run(path, mode, a.until_ms)
        summary[mode] = {"as5_utility": row["utility"], "seconds": secs,
                         "stats": {f"{sw}-{far}": v for (sw, far), v in stats.items()}}
        print(f"\n{mode}: AS5 utility ${row['utility']:.0f} (whole AS, {secs:.1f} s)")
        for sw, name in ((52, "hub 52 -> IXP 6"), (55, "switch 55 -> hub")):
            print(f"  {name}: {'AS':>4} {'$/Mb':>5} {'offered':>8} {'deliv.':>7} {'on time':>8} {'%':>5}")
            tot = defaultdict(float)
            for far in sorted(FAR):
                st = stats.get((sw, far), {})
                for k in ("offered", "delivered", "on_time"):
                    tot[k] += st.get(k, 0)
                off, dl, ot = (st.get(k, 0) / secs for k in ("offered", "delivered", "on_time"))
                pct = 100 * ot / off if off else 0
                print(f"  {'':16} {far:>4} {FAR[far]:>5.2f} {off:>8.3f} {dl:>7.3f} {ot:>8.3f} {pct:>5.1f}")
            off, dl, ot = (tot[k] / secs for k in ("offered", "delivered", "on_time"))
            print(f"  {'':16} {'all':>4} {'':>5} {off:>8.3f} {dl:>7.3f} {ot:>8.3f} {100 * ot / off if off else 0:>5.1f}")
    (OUT / "summary.json").write_text(json.dumps(summary, indent=1) + "\n")
    print(f"\n{OUT / 'summary.json'}")


if __name__ == "__main__":
    main()
