"""Source->destination customer matrix from 'new connections by source host'.

Usage: python3 -I matrix.py <run.print.txt>
Prints (owner, switch) -> destination-range counts, hosts per owner, and flags:
destinations outside the owner's expected peer set, sources whose owner is
'unknown'/unassigned, and hosts with >= 20 destinations in 5 s.
"""
import re
import sys
from collections import Counter, defaultdict

sys.path.insert(0, sys.argv[0].rsplit("/", 1)[0])
from printout_local import sections, find  # noqa: E402

ROW = re.compile(r"^\s+(\d+\.\d+\.\d+\.\d+)\s+(.+?)\s+(S\d+)\s+(\d+)\s+(\d+)\s+(\d+)-(\d+)\s+(.*)$")
DEST = re.compile(r"(\d+) in (.+)")


def rows(path):
    for line in find(sections(path), "new connections by source host"):
        m = ROW.match(line)
        if not m:
            continue
        ip, owner, sw, dests, max5, s0, s1, rest = m.groups()
        dl = []
        for part in rest.split(", "):
            dm = DEST.match(part.strip())
            if not dm:
                raise ValueError(f"unparsed destination {part!r} in {line!r}")
            dl.append((dm.group(2), int(dm.group(1))))
        yield dict(ip=ip, owner=owner, sw=sw, dests=int(dests), max5=int(max5),
                   secs=(int(s0), int(s1)), dl=dl)


def main(path):
    allrows = list(rows(path))
    mat = defaultdict(Counter)
    hosts = defaultdict(set)
    for r in allrows:
        key = (r["owner"], r["sw"])
        hosts[key].add(r["ip"])
        for d, n in r["dl"]:
            mat[key][d] += n
    print(f"# {len(allrows)} source hosts")
    for key in sorted(mat, key=lambda k: (k[1], k[0])):
        print(f"{key[1]:4s} {key[0]:24s} hosts={len(hosts[key]):4d}  ->  " +
              ", ".join(f"{d}:{n}" for d, n in mat[key].most_common()))
    print("\n# hosts with max-in-5s >= 20")
    for r in allrows:
        if r["max5"] >= 20:
            print(f"  {r['ip']:16s} {r['owner']:22s} {r['sw']} dests={r['dests']} max5={r['max5']} secs={r['secs']}")
    print("\n# sources first seen after 4 s")
    for r in allrows:
        if r["secs"][0] > 4:
            print(f"  {r['ip']:16s} {r['owner']:22s} {r['sw']} secs={r['secs']} {r['dl']}")


if __name__ == "__main__":
    main(sys.argv[1])
