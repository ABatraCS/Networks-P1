#!/usr/bin/env python3
"""World 2 as of the 2026-11-11 23:37 snapshot (a4-notes/worlds/world-2.md), on the local full ring.
We are AS 29 (sector 7). AS 14 (RedBull) owns a microwave IXP 3 -> 7; AS 19 (123455) an ordinary link IXP 4 -> 0.
Usage: w2.py OUTDIR [scenario ...]"""
import json, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

REPO = "/media/karmanyaahm/code/code/school/networks/Networks-P1"
SIM = f"{REPO}/target/release/competitive_net_sim"
PROG = f"{REPO}/submission/switch.wasm"
SET = f"{REPO}/examples/agreements"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)
ME = 29
base = open(f"{REPO}/worlds/practice/full.toml").read().replace("../../", REPO + "/")

def sector(a): return (a - 1) // 4
def neighbours(a):
    return [b for b in range(1, 33) if b != a and (sector(b) - sector(a)) % 8 in (0, 1, 7)]
def agreement(kind, a, b, prog, terms="{ }", mx=100000):
    return f'\n[[a4.agreement]]\nparties = [{a}, {b}]\nlinks = [[{a}, {b}, "{kind}"]]\nprogram = "{SET}/{prog}/target/wasm32-unknown-unknown/release/agreement_{prog}.wasm"\nterms = {terms}\ncaps = [{mx}, {mx}]\n'
def peer(a, b): return agreement("peer", a, b, "peering")
def transit(buyer, seller, price): return agreement("transit", buyer, seller, "transit", f"{{ price = {price} }}")

def set_link_cap(text, a, b, cap):
    new, n = re.subn(rf"(\[\[link\]\]\na = {a}\nb = {b}\ncapacity_mbps = )\S+", rf"\g<1>{cap}", text)
    assert n == 1, (a, b, n); return new

def add_cross(text, owner, hub, far_hubs, cap, lat_us):
    sw = owner * 10 + 5
    s = f"\n[[switch]]\nid = {sw}\nas_id = {owner}\n\n[[link]]\na = {hub}\nb = {sw}\ncapacity_mbps = {cap}\nlatency_us = {lat_us}\n"
    for h in far_hubs:
        s += f"\n[[link]]\na = {sw}\nb = {h}\ncapacity_mbps = 20\nlatency_us = 1000\n"
    i = text.index("\n[a4]\n")
    return text[:i] + s + text[i:]

# Hardware in the snapshot: our second cable, RedBull's microwave (141 -> 145 at IXP 7), 123455's ordinary link (191 -> 195 at IXP 0).
IXP7 = [252, 262, 272, 282, 291, 301, 311, 321]
IXP0 = [292, 302, 312, 322, 11, 21, 31, 41]
world = set_link_cap(base, 291, 292, 20)
world = add_cross(world, 14, 141, IXP7, 5, 12000)
world = add_cross(world, 19, 191, IXP0, 10, 22000)

OUR_SIGNED = [2, 3, 4, 26, 28, 30, 31, 32]
OUR_PENDING = [1, 25, 27]
# The link owners' own far-IXP neighbours (besides base neighbours): everyone at the far IXP.
FAR = {14: [25, 26, 27, 28, 29, 30, 31, 32], 19: [29, 30, 31, 32, 1, 2, 3, 4]}

def others(mode):
    """Agreements not involving us. 'known': ledger rows only. 'mesh': every other pair of base neighbours peers,
    ledger transit kept as transit (26 buys from 14, 2 buys from 19)."""
    s = transit(26, 14, 0.9) + transit(2, 19, 0.85)
    known = [(32, 2), (3, 2), (19, 14), (20, 19), (16, 20), (21, 20), (18, 20)]
    if mode == "known":
        return s + "".join(peer(a, b) for a, b in known)
    for a in range(1, 33):
        for b in neighbours(a):
            if a < b and ME not in (a, b):
                s += peer(a, b)
    return s

def ours(peers, redbull=None, wire=None):
    s = "".join(peer(ME, b) for b in peers)
    if redbull is not None: s += transit(ME, 14, redbull)
    if wire is not None: s += transit(ME, 19, wire)
    return s

def scenarios():
    S = {}
    for mode in ("mesh", "known"):
        o = others(mode)
        allp = OUR_SIGNED + OUR_PENDING
        S[f"{mode}_signed"] = world + o + ours(OUR_SIGNED)
        S[f"{mode}_allpeers"] = world + o + ours(allp)
        S[f"{mode}_redbull"] = world + o + ours(allp, redbull=1.2)
        S[f"{mode}_wire"] = world + o + ours(allp, wire=0.85)
        S[f"{mode}_both"] = world + o + ours(allp, redbull=1.2, wire=0.85)
    o = others("mesh"); allp = OUR_SIGNED + OUR_PENDING
    def mates(ms): return "".join(transit(m, 14, 1.2) for m in ms)
    for tag, kw in [("none", {}), ("wire", {"wire": 0.85}), ("redbull", {"redbull": 1.2}), ("both", {"redbull": 1.2, "wire": 0.85}),
                    ("redbull90", {"redbull": 0.9}), ("both90", {"redbull": 0.9, "wire": 0.85})]:
        S[f"bevo_{tag}"] = world + o + mates([32]) + ours(allp, **kw)
    # cost focus: buy cheap transit from AS 1 (sector 0) and AS 25 (sector 6) instead of peering with them
    rest = [b for b in allp if b not in (1, 25)]
    ring = transit(ME, 1, 0.2) + transit(ME, 25, 0.2)
    S["cost_wire_ring"] = world + o + mates([32]) + ours(rest, wire=0.85) + ring
    S["cost_ring_only"] = world + o + mates([32]) + ours(rest) + ring
    S["cost_wire_ring_rb80"] = world + o + mates([32]) + ours(rest, redbull=0.8, wire=0.85) + ring
    S["cost_wire_ring50"] = world + o + mates([32]) + ours(rest, wire=0.85) + transit(ME, 1, 0.5) + transit(ME, 25, 0.5)
    S["rivals1_both"] = world + o + mates([30]) + ours(allp, redbull=1.2, wire=0.85)
    S["rivals3_both"] = world + o + mates([30, 31, 32]) + ours(allp, redbull=1.2, wire=0.85)
    S["rivals3_wire"] = world + o + mates([30, 31, 32]) + ours(allp, wire=0.85)
    S["rivals3_none"] = world + o + mates([30, 31, 32]) + ours(allp)
    S["rivals3_redbull"] = world + o + mates([30, 31, 32]) + ours(allp, redbull=1.2)
    return S

def run(name, text):
    wp = f"{OUT}/{name}.toml"; open(wp, "w").write(text)
    r = subprocess.run([SIM, "run-a4", wp, "--program", PROG, "--as", str(ME), "--json", f"{OUT}/{name}.json"], capture_output=True, text=True)
    open(f"{OUT}/{name}.txt", "w").write(r.stdout + r.stderr)
    if r.returncode != 0: return name, None, r.stderr[-500:]
    return name, {x["as_id"]: x for x in json.load(open(f"{OUT}/{name}.json"))}, r.stdout.splitlines()[0]

if __name__ == "__main__":
    S = scenarios(); want = sys.argv[2:] or list(S)
    with ThreadPoolExecutor(3) as ex:
        for name, d, info in ex.map(lambda n: run(n, S[n]), want):
            if d is None: print(name, "FAILED", info); continue
            a = d[ME]
            print(f"{name:16s} util {a['utility']:6.0f} homes {sum(a['homes'].values()):5.0f} comp {sum(a['companies'].values()):5.0f} "
                  f"(Jane {a['companies']['Jane Street']:4.0f} q {a['q']['Jane Street']:.2f}) T1 {a['tier1_fee']:5.0f} "
                  f"paid {json.dumps({k: round(v) for k, v in a['paid_to'].items()})} | mates q " +
                  " ".join(f"{d[k]['q']['Jane Street']:.2f}" for k in (30, 31, 32)) +
                  f" | AS14 {d[14]['utility']:.0f} AS19 {d[19]['utility']:.0f}" + ("" if "0 programs stopped" in info else " | " + info[-40:]), flush=True)
