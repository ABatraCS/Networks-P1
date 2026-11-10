# Exact IP capacity from truth logs 1 and 2

Both old logs decode completely: run1 64,509 bytes, run2 50,490 bytes. These
counts union full source/destination IPs in PAIRS, explicit HOSTS, and resolved
/32 local/address traffic at each reporting switch. A /24 is never expanded
into guessed hosts. These are **observed lower bounds**, not complete packet
inventories or a promise about a future hidden run. Old discovery collisions,
lost punts and missing reports can hide additional IPs. A zero means no exact
identity was recovered, not no traffic; transit-only switches are especially
poorly covered by endpoint discovery.

| Switch | Run1 exact IPs | Run2 exact IPs |
|---|---:|---:|
| S0 | 2 | 2 |
| S1 | 8 | 8 |
| S2 | 221 | 230 |
| S3 | 17 | 17 |
| S4 | 5 | 5 |
| S5 | 0 | 0 |
| S6 | 6 | 6 |
| S7 | 248 | 290 |
| S8 | 7 | 7 |
| S9 | 2 | 2 |
| S10 | 2 | 0 |
| S11 | 5 | 0 |
| S12 | 9 | 9 |
| S13 | 3 | 3 |
| S14 | 0 | 0 |
| **Network-wide distinct union** | **368** | **399** |

The current **350 identities per switch** exceeds the observed maximum by 60
IPs in run2, but that headroom is not a completeness guarantee. Keep explicit
unknown-destination volume and capacity rejection telemetry. The user chose a
separate **512-IP shared log dictionary**, which exceeds the observed global
union by 113 in run2. It compresses records from all switches without requiring
500 counters at every switch. Additional log IPs fall back to lossless literals.
The TinyVM allocation and 100 ms polling schedule remain unchanged.

Reproduce:

```
python3 scripts/run3-ip-capacity.py runs/submit/run1/team.log runs/submit/run2/team.log
```

[Machine-readable results and source hashes](../../worlds/run3-validation/results/2026-11-07-truth-ip-capacity.json).
