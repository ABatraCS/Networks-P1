"""Write copies of worlds/lossy/run16.toml (an 18-packet harness queue on
S6->S7) under the given directory, one per queue depth: q<N>.toml. The
team log cap is raised to 64 KiB so truncation can't hide rows.
    python3 -I make_queue_worlds.py <repo> <outdir> <depth> [<depth> ...]"""
import re
import sys
from pathlib import Path

if len(sys.argv) < 4:
    sys.exit(__doc__)
repo, out, depths = Path(sys.argv[1]), Path(sys.argv[2]), [int(d) for d in sys.argv[3:]]
base = (repo / "worlds/lossy/run16.toml").read_text()
base = re.sub(r"^log_cap_bytes = \d+", "log_cap_bytes = 65536", base, flags=re.M)
blocks = re.split(r"(?=^\[)", base, flags=re.M)
queue = [i for i, b in enumerate(blocks)
         if b.startswith("[[harness.queue]]")
         and re.search(r"^switch = 6$", b, re.M) and re.search(r"^toward = 7$", b, re.M)]
if len(queue) != 1:
    sys.exit(f"expected one S6->S7 harness queue, found {len(queue)}")
for depth in depths:
    edited = list(blocks)
    edited[queue[0]] = re.sub(r"^packets = \d+$", f"packets = {depth}", blocks[queue[0]], flags=re.M)
    (out / f"q{depth}.toml").write_text("".join(edited))
print("ok", len(depths), "worlds")
