#!/usr/bin/env python3
# Rewrite a practice world onto the hidden 3x5 grid of SUBMITTING.md:
# switches 0-14 and its 22 links (speeds and delays left at the defaults),
# with the apps on switches 3, 4 and 5 moved to 8, 10 and 14 to spread
# them over the grid.
#
#   scripts/make-grid-world.py worlds/practice/truth/run-c.toml grid-c.toml
import re, sys

src, dst = sys.argv[1], sys.argv[2]
text = open(src).read()
links = [(0,1),(0,5),(1,2),(1,6),(2,3),(2,7),(3,4),(3,8),(4,9),(5,6),(5,10),(6,7),(6,11),
         (7,8),(7,12),(8,9),(8,13),(9,14),(10,11),(11,12),(12,13),(13,14)]
move = {0: 0, 1: 1, 2: 2, 3: 8, 4: 10, 5: 14}
head, rest = text.split("[[switch]]", 1)
body = rest[rest.index("[[app]]"):]
body = re.sub(r"^switch = (\d+)$", lambda m: f"switch = {move[int(m.group(1))]}", body, flags=re.M)
topo = "".join(f"[[switch]]\nid = {i}\n\n" for i in range(15))
topo += "".join(f"[[link]]\na = {a}\nb = {b}\n\n" for a, b in links)
open(dst, "w").write(head + topo + body)
