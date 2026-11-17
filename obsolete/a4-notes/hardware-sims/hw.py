#!/usr/bin/env python3
"""Hardware/agreement scenarios on the full ring, AS 1 = our switch, others starter.
Usage: hw.py OUTDIR [scenario ...]"""
import json, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

REPO = "/media/karmanyaahm/code/code/school/networks/Networks-P1"
SIM = f"{REPO}/target/release/competitive_net_sim"
PROG = f"{REPO}/submission/switch.wasm"
SET = f"{REPO}/examples/agreements"
OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)

base_text = open(f"{REPO}/worlds/practice/full.toml").read().replace("../../", REPO + "/")

def sector(a): return (a - 1) // 4
def neighbours(a):
    s = sector(a)
    return [b for b in range(1, 33) if b != a and (sector(b) - s) % 8 in (0, 1, 7)]

def agreement(kind, a, b, prog, terms="{ }", mx=100000):
    return f'\n[[a4.agreement]]\nparties = [{a}, {b}]\nlinks = [[{a}, {b}, "{kind}"]]\nprogram = "{SET}/{prog}/target/wasm32-unknown-unknown/release/agreement_{prog}.wasm"\nterms = {terms}\ncaps = [{mx}, {mx}]\n'

def peer(a, b): return agreement("peer", a, b, "peering")
def transit(buyer, seller, price): return agreement("transit", buyer, seller, "transit", f"{{ price = {price} }}")
def backup(buyer, seller, fee, price): return agreement("backup", buyer, seller, "backup", f"{{ fee = {fee}, price = {price} }}")

def mesh(only=None):
    s = ""
    for a in range(1, 33):
        for b in neighbours(a):
            if a < b and (only is None or a in only or b in only):
                s += peer(a, b)
    return s

def set_link_cap(text, a, b, cap):
    pat = re.compile(rf"(\[\[link\]\]\na = {a}\nb = {b}\ncapacity_mbps = )\S+")
    new, n = pat.subn(rf"\g<1>{cap}", text)
    assert n == 1, (a, b, n)
    return new

def set_buffer(text, sw, bytes_):
    pat = re.compile(rf"(\[\[switch\]\]\nid = {sw}\nas_id = \d+\n)")
    new, n = pat.subn(rf"\g<1>queue_capacity_bytes = {bytes_}\n", text)
    assert n == 1, sw
    return new

FAR_HUBS = [132, 142, 152, 162, 171, 181, 191, 201]  # at IXP 4: AS 13-16 east hubs, AS 17-20 west hubs
def cross_link(text, cap, lat_us, hub=11, far_buf=None, far_hubs=None):
    sw = "\n[[switch]]\nid = 15\nas_id = 1\n" + (f"queue_capacity_bytes = {far_buf}\n" if far_buf else "")
    links = f"\n[[link]]\na = {hub}\nb = 15\ncapacity_mbps = {cap}\nlatency_us = {lat_us}\n"
    for h in (far_hubs or FAR_HUBS):
        links += f"\n[[link]]\na = 15\nb = {h}\ncapacity_mbps = 20\nlatency_us = 1000\n"
    # switches and links must precede [a4]; insert before the first [a4] table
    i = text.index("\n[a4]\n")
    return text[:i] + sw + links + text[i:]

def failures(rows):
    s = '[schedule]\nworld = "full"\nseed = 0\nrecovery_budget_ms = 1000\nduration_ms = 10000\n'
    for (a, b, d, u) in rows:
        s += f"\n[[failure]]\nlink = [{a}, {b}]\ndown_ms = {d}\nup_ms = {u}\n"
    return s

PASS = lambda up1: [(11, 12, 3000, up1), (21, 22, 3000, 7000)]           # N pass of sector 0: AS 1 and AS 2
CROSS = lambda up1: [(11, 12, 3000, up1)]                                # AS 1 crossing alone
IXP0_PEERS = [21, 31, 41, 292, 302, 312, 322]
PORT = lambda up1: [(11, b, 3000, up1) for b in IXP0_PEERS]              # AS 1's IXP port at IXP 0

def scenarios():
    S = {}
    m = mesh()
    far_peers = "".join(peer(1, f) for f in range(13, 21))
    others_mesh = "".join(peer(a, b) for a in range(2, 33) for b in neighbours(a) if a < b and b != 1)
    S["mesh"] = (base_text + m, None)
    S["mesh_cable"] = (set_link_cap(base_text, 11, 12, 20) + m, None)
    S["mesh_buf11"] = (set_buffer(base_text, 11, 25000) + m, None)
    S["mesh_buf12"] = (set_buffer(base_text, 12, 25000) + m, None)
    S["mesh_pass"] = (base_text + m, PASS(7000))
    S["mesh_pass_crew"] = (base_text + m, PASS(5000))
    S["mesh_pass_backup"] = (base_text + m + backup(1, 3, 0, 0), PASS(7000))
    S["mesh_pass_crew_backup"] = (base_text + m + backup(1, 3, 0, 0), PASS(5000))
    S["mesh_port"] = (base_text + m, PORT(7000))
    S["mesh_port_crew"] = (base_text + m, PORT(5000))
    S["mesh_cross"] = (base_text + m, CROSS(7000))
    S["mesh_cross_crew"] = (base_text + m, CROSS(5000))
    far_peers = "".join(peer(1, f) for f in range(13, 21))
    S["mesh_mw_farpeer"] = (cross_link(base_text, 5, 12000) + m + far_peers, None)
    S["mesh_ord_farpeer"] = (cross_link(base_text, 10, 22000) + m + far_peers, None)
    # east hub 12 is at IXP 1; across the ring is IXP 5: AS 17-20 east hubs and AS 21-24 west hubs
    S["mesh_mw_east_farpeer"] = (cross_link(base_text, 5, 12000, hub=12, far_hubs=[172, 182, 192, 202, 211, 221, 231, 241]) + m + "".join(peer(1, f) for f in range(17, 25)), None)
    S["mesh_mw_t1only"] = (cross_link(base_text, 5, 12000) + m + transit(1, 17, 0.5), None)
    S["mesh_mw_t1only_buf15"] = (cross_link(base_text, 5, 12000, far_buf=25000) + m + transit(1, 17, 0.5), None)
    S["mesh_mw_t1only_buf11"] = (cross_link(set_buffer(base_text, 11, 25000), 5, 12000) + m + transit(1, 17, 0.5), None)
    S["tier1only_buf"] = (set_buffer(set_buffer(base_text, 11, 25000), 12, 25000), None)
    S["mesh_pass_buf"] = (set_buffer(set_buffer(base_text, 11, 25000), 12, 25000) + m, PASS(7000))
    # big transit provider: AS 1 sells transit to all 11 neighbours at $0.50/Mb
    sellall = "".join(transit(b, 1, 0.5) for b in neighbours(1))
    cable = lambda t: set_link_cap(t, 11, 12, 20)
    bufs = lambda t: set_buffer(set_buffer(t, 11, 25000), 12, 25000)
    for tag, extra in [("solo", ""), ("mesh", others_mesh)]:
        S[f"tp_{tag}"] = (base_text + extra + sellall, None)
        S[f"tp_{tag}_cable"] = (cable(base_text) + extra + sellall, None)
        S[f"tp_{tag}_buf"] = (bufs(base_text) + extra + sellall, None)
        S[f"tp_{tag}_cable_buf"] = (bufs(cable(base_text)) + extra + sellall, None)
        S[f"tp_{tag}_pass"] = (base_text + extra + sellall, PASS(7000))
        S[f"tp_{tag}_pass_crew"] = (base_text + extra + sellall, PASS(5000))
        S[f"tp_{tag}_pass_cable"] = (cable(base_text) + extra + sellall, PASS(7000))
        S[f"tp_{tag}_pass_crew_cable"] = (cable(base_text) + extra + sellall, PASS(5000))
    S["tp_solo_mw"] = (cross_link(base_text, 5, 12000) + sellall + far_peers, None)
    S["tp_solo_mw_cable_buf"] = (cross_link(bufs(cable(base_text)), 5, 12000, far_buf=25000) + sellall + far_peers, None)
    S["mesh_ord_t1only"] = (cross_link(base_text, 10, 22000) + m + transit(1, 17, 0.5), None)
    # transit sold by AS 1 to one AS on each side (AS 5 in sector 1, AS 29 in sector 7)
    sell = transit(5, 1, 0.5) + transit(29, 1, 0.5)
    S["mesh_sell2"] = (base_text + m + sell, None)
    S["mesh_sell2_cable"] = (set_link_cap(base_text, 11, 12, 20) + m + sell, None)
    S["mesh_sell2_buf"] = (set_buffer(set_buffer(base_text, 11, 25000), 12, 25000) + m + sell, None)
    # microwave, AS 1 sells transit to far AS 17 and buys from it
    S["mesh_mw_far_t1"] = (cross_link(base_text, 5, 12000) + m + far_peers.replace(peer(1, 17), "") + transit(1, 17, 0.5), None)
    S["mesh_mw_far_sell"] = (cross_link(base_text, 5, 12000) + m + far_peers.replace(peer(1, 17), "") + transit(17, 1, 0.5), None)
    # passive world: only AS 1 peers with its 11 neighbours
    p = "".join(peer(1, b) for b in neighbours(1))
    S["passive"] = (base_text + p, None)
    S["passive_cable"] = (set_link_cap(base_text, 11, 12, 20) + p, None)
    S["passive_buf"] = (set_buffer(set_buffer(base_text, 11, 25000), 12, 25000) + p, None)
    S["passive_mw_farpeer"] = (cross_link(base_text, 5, 12000) + p + far_peers, None)
    S["passive_pass"] = (base_text + p, PASS(7000))
    S["passive_pass_crew"] = (base_text + p, PASS(5000))
    # peering selectivity: other ASes all peer with each other; AS 1 peers with a subset
    others = "".join(peer(a, b) for a in range(2, 33) for b in neighbours(a) if a < b and b != 1)
    def p1(keep): return others + "".join(peer(1, b) for b in keep)
    nb = neighbours(1)
    S["peer_none"] = (base_text + p1([]), None)
    S["peer_nosector"] = (base_text + p1([b for b in nb if b > 4]), None)
    S["peer_onlysector"] = (base_text + p1([2, 3, 4]), None)
    S["peer_noW"] = (base_text + p1([b for b in nb if sector(b) != 7]), None)
    S["peer_noE"] = (base_text + p1([b for b in nb if sector(b) != 1]), None)
    for x in nb:
        S[f"peer_drop{x}"] = (base_text + p1([b for b in nb if b != x]), None)
    S["peer_nosector_pass"] = (base_text + p1([b for b in nb if b > 4]), PASS(7000))
    S["tier1only"] = (base_text, None)
    S["tier1only_pass"] = (base_text, PASS(7000))
    S["tier1only_pass_crew"] = (base_text, PASS(5000))
    return S

def run(name, world, fail):
    wp = f"{OUT}/{name}.toml"; open(wp, "w").write(world)
    cmd = [SIM, "run-a4", wp, "--program", PROG, "--as", "1", "--json", f"{OUT}/{name}.json"]
    if fail:
        fp = f"{OUT}/{name}.fail.toml"; open(fp, "w").write(failures(fail)); cmd += ["--failures", fp]
    r = subprocess.run(cmd, capture_output=True, text=True)
    open(f"{OUT}/{name}.txt", "w").write(r.stdout + r.stderr)
    if r.returncode != 0:
        return name, None, r.stderr[-400:]
    d = {x["as_id"]: x for x in json.load(open(f"{OUT}/{name}.json"))}
    return name, d, r.stdout.splitlines()[0]

if __name__ == "__main__":
    S = scenarios()
    want = sys.argv[2:] or list(S)
    with ThreadPoolExecutor(3) as ex:
        for name, d, info in ex.map(lambda n: run(n, *S[n]), want):
            if d is None:
                print(name, "FAILED", info); continue
            a = d[1]
            settle = sum(a["paid_to"].values()) if a["paid_to"] else 0
            print(f"{name:24s} util {a['utility']:8.0f} homes {sum(a['homes'].values()):6.0f} comp {sum(a['companies'].values()):6.0f} "
                  f"T1 {a['tier1_fee']:6.0f} in {sum(a['paid_by'].values()) if a['paid_by'] else 0:5.0f} out {settle:5.0f} "
                  f"q " + " ".join(f"{k[:4]}={v:.2f}" for k, v in a["q"].items()) + f" | AS2-4 util " + " ".join(f"{d[k]['utility']:.0f}" for k in (2, 3, 4))
                  + " | far17 " + f"{d[17]['utility']:.0f}", flush=True)
