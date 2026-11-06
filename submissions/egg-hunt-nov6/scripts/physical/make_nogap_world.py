"""Write worlds/truth-like/run1.toml with every [[harness.keepalive_gap]]
block removed, as nogap.toml under the given directory.
    python3 -I make_nogap_world.py <repo> <outdir>"""
import re
import sys
from pathlib import Path

if len(sys.argv) != 3:
    sys.exit(__doc__)
repo, out = Path(sys.argv[1]), Path(sys.argv[2])
blocks = re.split(r"(?=^\[)", (repo / "worlds/truth-like/run1.toml").read_text(), flags=re.M)
kept = [block for block in blocks if not block.startswith("[[harness.keepalive_gap]]")]
if len(kept) == len(blocks):
    sys.exit("no [[harness.keepalive_gap]] blocks found")
(out / "nogap.toml").write_text("".join(kept))
print("ok", len(blocks) - len(kept), "gaps removed")
