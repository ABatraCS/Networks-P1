"""Write two copies of worlds/login/run02.toml (no failures, run-1 customers)
under the given directory: vault-plain.toml as is, vault-echo.toml with
`echo = true` on Vault (app 218). The team log cap is raised to 64 KiB so
truncation can't hide rows. Also writes names.txt from the world's apps.
    python3 -I make_vault_worlds.py <repo> <outdir>"""
import re
import sys
from pathlib import Path

repo, out = Path(sys.argv[1]), Path(sys.argv[2])
base = (repo / "worlds/login/run02.toml").read_text()
base = re.sub(r"^log_cap_bytes = \d+", "log_cap_bytes = 65536", base, flags=re.M)
blocks = re.split(r"(?=^\[\[)", base, flags=re.M)
vault = [i for i, b in enumerate(blocks) if b.startswith("[[app]]") and re.search(r"^id = 218$", b, re.M)]
if len(vault) != 1:
    sys.exit(f"expected one Vault block, found {len(vault)}")
echoed = list(blocks)
echoed[vault[0]] = blocks[vault[0]].rstrip() + "\necho = true\n\n"
(out / "vault-plain.toml").write_text("".join(blocks))
(out / "vault-echo.toml").write_text("".join(echoed))
names = [(re.search(r'^prefix = "(.*)"', b, re.M), re.search(r'^name = "(.*)"', b, re.M))
         for b in blocks if b.startswith("[[app]]")]
(out / "names.txt").write_text("".join(f"{p.group(1)}  {n.group(1)}\n" for p, n in names if p and n))
print("ok", len(names), "apps")
