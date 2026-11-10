"""Decode a run3 team log with run3-validation.py's strict decoder and expose normalized rows plus customer naming."""
import importlib.util
import ipaddress
import json
import sys
from pathlib import Path

RUN3 = Path(__file__).resolve().parents[1]
REPO = RUN3.parents[2]

sys.path.insert(0, str(REPO / "scripts"))
_spec = importlib.util.spec_from_file_location("run3_validation", REPO / "scripts/run3-validation.py")
validation = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(validation)


def load_customers(path=RUN3 / "customers.txt"):
    """Return (network, name) sorted most-specific first so /32 carve-outs win over their /24."""
    entries = []
    for line in path.read_text().splitlines():
        if line.strip():
            prefix, name = line.split(None, 1)
            entries.append((ipaddress.ip_network(prefix), name.strip()))
    return sorted(entries, key=lambda entry: -entry[0].prefixlen)


CUSTOMERS = load_customers()


def ip_text(ip):
    return str(ipaddress.ip_address(ip)) if isinstance(ip, int) else str(ip)


def owner(ip):
    address = ipaddress.ip_address(ip)
    return next((name for network, name in CUSTOMERS if address in network), "?")


def load(path=RUN3 / "team.log"):
    raw = Path(path).read_bytes()
    records, used, _ = validation.decode_records(raw)
    if used != len(raw):
        raise ValueError(f"decoded {used} of {len(raw)} bytes")
    return records, validation.normalize_records(records)


if __name__ == "__main__":
    records, rows = load()
    out = Path(sys.argv[1])
    with out.open("w") as handle:
        for row in rows:
            handle.write(json.dumps(row) + "\n")
    kinds = {}
    for row in rows:
        kinds[row["kind"]] = kinds.get(row["kind"], 0) + 1
    print(f"{len(records)} records -> {len(rows)} rows: {kinds}")
