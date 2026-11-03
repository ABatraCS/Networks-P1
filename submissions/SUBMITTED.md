# What went to the server

Every truth run and claim we sent, in order, and what came back. Each
claim's files are in `runs/submit/claim-*/` (`switch.wasm`, `detect.wasm`,
`SHA256SUMS`, `COMMIT`, and `RESULT.txt` with the reply).

| # | Sent | What | Files | Result |
|---|---|---|---|---|
| T1 | truth run 1 | S7 logs everything, 15 customers | `submissions/run1/` | 64,509 B log; read in `submissions/run1/FINDINGS.md` |
| C1 | claim 1 | S5 goes down and comes back | `runs/submit/claim-s5/` | **Won egg 20 · Failure · The rebooting switch** |
| C2 | claim 2 | S1-S2 asymmetric delay (local egg 24) | `runs/submit/claim-asym12/` | **Won egg 14 · Link · The one-way slow link** |
| C3 | claim 3 | Mapper's traceroute from S4 (local egg 30, #26) | `runs/submit/claim-egg30/` | No egg. Mapper probing is most likely its normal behaviour. 24 points |
| C4 | claim 4 | 0-1 and 10-11 down together (local egg 25, #22) | `runs/submit/claim-egg25/` | **Won egg 19 · Failure · The shared risk link group (SRLG)**. 32 points |
| C5 | claim 5 | 12-13 periodic capacity drop (local egg 28, #24) | `runs/submit/claim-egg28/` | **Won egg 15 · Link · The breathing link**. 48 points |
| C6 | claim 6 | Link 1-6 flapping (local egg 26, #23) | `runs/submit/claim-egg26/` | **Won egg 18 · Failure · The flapping link**. 56 points |
| C7 | claim 7 | UDP flood into S2 (local egg 31, #20) | `runs/submit/claim-egg31/` | No egg. 56 points |

Won: eggs 14, 15, 18, 19 and 20, 56 of 200 points. Claims used: 7 of 30.

Ready, not sent (local egg, PR): 32 S8 flow stops (#21; its detector is
being reworked: the S8 flow is unnumbered TCP, which the worlds don't
reproduce), 27 13-14 slow both ways (#19), 29 S6->S7 lossy hop (#25).
