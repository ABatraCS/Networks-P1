# Observed pair demand in truth runs 1 and 2

Read-only independent investigation on 2026-11-07, checked against implementation
`e38d4d1`. These are **recorded lower bounds**, not complete traffic inventories.
Both logs decode fully with `scripts/stress-check.py`.

| Measurement | Run1 | Run2 |
|---|---:|---:|
| Bytes decoded / log bytes | 64,509 / 64,509 | 50,490 / 50,490 |
| Legacy PAIRS records | 88 | 84 |
| Pair rows | 535 | 596 |
| Unique directed `(src,dst)` | 535 | 596 |
| Unique `(switch,src,dst)` | 535 | 596 |
| Self-pairs (all reported in bin 0) | 50 | 46 |
| Nonself directed pairs | 485 | 550 |
| Distinct endpoint IPs | 368 | 399 |
| Legacy PAIRS bytes | 4,720 | 5,188 |

Reverse directions are different pairs. No duplicates or cross-switch replication
occur in these recorded PAIRS rows. Report bins span 0–38. Self-pairs are kept
separate because startup announcements can consume inventory without a useful
application peer relationship; they are still real recorded identities.

| Switch | Run1 rows (self) | Run2 rows (self) |
|---|---:|---:|
| S0 | 2 (1) | 2 (1) |
| S1 | 8 (4) | 8 (4) |
| S2 | 225 (6) | 240 (6) |
| S3 | 17 (3) | 17 (3) |
| S4 | 5 (3) | 5 (3) |
| S5 | 0 | 0 |
| S6 | 6 (4) | 6 (4) |
| S7 | 244 (10) | 297 (10) |
| S8 | 7 (4) | 7 (4) |
| S9 | 2 (1) | 2 (1) |
| S10 | 2 (1) | 0 |
| S11 | 5 (3) | 0 |
| S12 | 9 (7) | 9 (7) |
| S13 | 3 (3) | 3 (3) |
| S14 | 0 | 0 |

Zero means no observed PAIRS rows, not no traffic. Old first-punt limits,
permanent hash collisions and missing reports can hide additional pairs.

## Comparison with the new inventory

New inventory includes traffic class and ACKs: `(switch,src,dst,class)`. Old PAIRS
omits class and skips ACKs. ACKs can add a reverse identity or another class on
an already observed reverse data direction. TCP/UDP coexistence also adds rows.
The old logs do not establish an exact class-expanded total; adding one ACK pair
for every presumed TCP pair would be an assumption, not a measured bound.

Both the old discovery and the new TinyVM inventory operate at **host ingress**.
The current implementation's host-port guard and the independent oracle exclude
pure transit from discovery. Do not multiply historical counts by route length.
The same identity originating at multiple switches would consume separate rows,
but no such replication is evidenced by these recorded inventories.

The current public-simulator cases fit **771 rows / 4,086 B** and **775 / 4,088 B**,
including pair headers and inline definitions. That is 175–179 more rows than
run2 recorded. These cases are not truth runs. Effective row capacity depends
on dictionary contents, address reuse, batching and arrival order. The quota
still omitted 62/133 received rows in those models. Complete hidden-run demand,
and especially late-flood coverage, remain unproven.

## Reproduction and provenance

From the repository root:

```sh
python3 - <<'PY'
import hashlib, importlib.util
from pathlib import Path
s = importlib.util.spec_from_file_location('decoder', 'scripts/stress-check.py')
d = importlib.util.module_from_spec(s); s.loader.exec_module(d)
for run in (1, 2):
    raw = Path(f'runs/submit/run{run}/team.log').read_bytes()
    records, used, sizes = d.decode(raw)
    assert used == len(raw)
    rows = [(h[0], src, dst) for tag, h, cells in records if tag == 6
            for src, dst in cells]
    print(run, hashlib.sha256(raw).hexdigest(), used,
          'rows', len(rows), 'global', len({(s,t) for _,s,t in rows}),
          'switch-qualified', len(set(rows)),
          'self', sum(s == t for _,s,t in rows), 'bytes', sizes['pairs'])
    for sw in range(15):
        local = [(s,t) for w,s,t in rows if w == sw]
        print(sw, len(local), sum(s == t for s,t in local))
PY
```

[Machine-readable counts and source/decoder hashes](../../worlds/run3-validation/results/2026-11-07-truth-pair-capacity.json).
See [IP capacity](RUN3_IP_CAPACITY.md) for the separate per-switch identity budget.
