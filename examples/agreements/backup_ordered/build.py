#!/usr/bin/env python3
"""Build ordered-backup agreements offline and copy the WASMs to submission."""
import hashlib
from pathlib import Path
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def main():
    destination = ROOT / "submission/backup_ordered"
    destination.mkdir(parents=True, exist_ok=True)
    hashes = []
    for manifest in sorted(HERE.glob("w*/Cargo.toml")):
        subprocess.run([
            "cargo", "build", "--offline", "--locked", "--release",
            "--target", "wasm32-unknown-unknown", "--manifest-path", str(manifest),
            "--target-dir", str(HERE / "target"),
        ], check=True)
        name = re.search(r'^name = "([^"]+)"$', manifest.read_text(), re.MULTILINE).group(1)
        output = destination / f"{name}.wasm"
        shutil.copyfile(HERE / "target/wasm32-unknown-unknown/release" / output.name, output)
        hashes.append(f"{hashlib.sha256(output.read_bytes()).hexdigest()}  {output.name}\n")
        print(output.relative_to(ROOT), flush=True)
    (destination / "SHA256SUMS").write_text("".join(hashes))


if __name__ == "__main__":
    main()
