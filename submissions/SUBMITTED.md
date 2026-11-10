# What went to the server

Every truth run and claim we sent, in order, and what came back. Each
claim's files are in `runs/submit/claim-*/` (`switch.wasm`, `detect.wasm`,
`SHA256SUMS`, `COMMIT`, and `RESULT.txt` with the reply).

| # | Sent | What | Files | Result |
|---|---|---|---|---|
| T1 | truth run 1 | S7 logs everything, 15 customers | `submissions/run1/` | 64,509 B log; read in `submissions/run1/FINDINGS.md` |
| C1 | claim 1 | S5 goes down and comes back | `runs/submit/claim-s5/` | **Won egg 20 · Failure · The rebooting switch** |
| C2 | claim 2 | S1-S2 asymmetric delay (local egg 24) | `runs/submit/claim-asym12/` | **Won egg 14 · Link · The one-way slow link** |
| C3 | claim 3 | Mapper's traceroute from S4 (local egg 30, #26) | `runs/submit/claim-egg30/` | No egg: its rule was too loose (C10 won the same traffic). 24 points |
| C4 | claim 4 | 0-1 and 10-11 down together (local egg 25, #22) | `runs/submit/claim-egg25/` | **Won egg 19 · Failure · The shared risk link group (SRLG)**. 32 points |
| C5 | claim 5 | 12-13 periodic capacity drop (local egg 28, #24) | `runs/submit/claim-egg28/` | **Won egg 15 · Link · The breathing link**. 48 points |
| C6 | claim 6 | Link 1-6 flapping (local egg 26, #23) | `runs/submit/claim-egg26/` | **Won egg 18 · Failure · The flapping link**. 56 points |
| C7 | claim 7 | UDP flood into S2 (local egg 31, #20) | `runs/submit/claim-egg31/` | No egg. 56 points |
| C8 | Nov 3, 2026; reply at 10:29pm | 13-14 slow both ways (local egg 27, PR #19) | `runs/submit/claim-egg27/` | **Won egg 10 · Traffic · The shuffle**. 64 points |

| C9 | Nov 4, 2026; reply at 1:23pm | Login at S8 stops sending TCP data but continues receiving and sending ACKs (local egg 32) | `runs/submit/claim-egg32-login/` | **Won egg 17 · Failure · The hung server**. 68 points |
| C10 | Nov 4, 2026; reply at 11:17pm | One UDP sender's repeating 0-7 TTL ladder at S4, all run (Mapper; local egg 34, #31) | `runs/submit/claim-egg34/` | **Won egg 7 · Traffic · The traceroute**. 72 points |
| C11 | Nov 5, 2026; reply at 1:52am | S6->S7 drops while lightly loaded, behind a shallow queue (local egg 29, #25) | `runs/submit/claim-egg29/` | No egg. 72 points |

| C12 | Nov 5, 2026; reply at 1:45pm | Persistent unequal per-source delivery across S6->S7; two 10-second windows | `runs/submit/claim-bottleneck/` | No egg (full reply supplied). 72 points unchanged |

| C13 | Nov 5, 2026; reply at 2:41pm | Persistent bidirectional packet loss across S11–S12, measured by cumulative counters | `runs/submit/claim-wireloss/` | **Won egg 16 · Link · The leaky link**. 88 points |

| C14 | Nov 5, 2026; reply at 3:04pm | Persistent smaller TCP component from Netflix at S3, mean below 500 bytes, with ACKs tracking the main stream; fewer than 10 destination mismatches | `runs/submit/claim-netflix-side/` | **Won egg 1 · Customer · Netflix side channel**. 92 points |

| C15 | Nov 5, 2026; reply at 4:52pm | Detector/artifact identity not established by the supplied screenshot | `runs/submit/claim-15-feedback/` (reply only) | No egg. 92 points unchanged |
| C16 | Nov 5, 2026; reply at 10:56pm | Amazon: one S7 TCP source steady for 36 consecutive seconds within ±5% of its median, with same-/24 shoppers totaling >=12 active and >=12 silent seconds | `runs/submit/claim-amazon-bot/` | **Won egg 12 · Traffic · Amazon shopping bot**. 108 points |

| C17 | Nov 7, 2026; reply at 4:00pm | Submitted detector/artifacts not identified by feedback | `runs/submit/claim-17-feedback/` (reply only) | **Won egg 11 · Traffic · Cloudflare DDoS**. 116 points; +8, medium |
| C18 | Nov 8, 2026; reply at 1:27am | Echo; user associates the win with the Vault echo discussion; exact submitted artifacts unconfirmed | `runs/submit/claim-echo-feedback/` (reply only) | **Won egg 8 · Traffic · The echo**. 124 points; +8, medium |
| C19 | Nov 8, 2026; reply at 3:31am | Submitted detector/artifacts not identified by feedback | `runs/submit/claim-19-feedback/` (reply only) | No egg. 124 points |
| C20 | Nov 8, 2026; reply at 10:51am | Submitted detector/artifacts not identified by feedback | `runs/submit/claim-20-feedback/` (reply only) | No egg. 124 points |
| C21 | Nov 8, 2026; reply at 3:36pm | Submitted detector/artifacts not identified by feedback | `runs/submit/claim-21-feedback/` (reply only) | No egg. 124 points |
| C22 | Nov 8, 2026; reply at 9:12pm | Fortnite; exact submitted detector/artifacts unconfirmed | `runs/submit/claim-22-feedback/` (reply only) | **Won egg 13 · Traffic · Fortnite cheater**. 140 points; +16, hard |
| C23 | Nov 8, 2026; reply at 10:32pm | Sync late start, version 4: S1 per-source TCP initial silence then three or more qualifying bursts; attributed from the preceding Downloads handoff | `runs/submit/claim-sync-late-start/` | **No new egg.** 140 points unchanged |

| C24 | Nov 8, 2026; reply at 10:47pm | Steam: near-capacity paired peak with a low active average during spare-capacity, zero-drop intervals; attributed from the preceding Downloads handoff | `runs/submit/claim-steam-headroom/` | **Won egg 6 · Customer · Steam polite downloader**. 156 points; +16, hard |

| C25 | Nov 8, 2026; reply at 11:24pm | Camera drops: S6→S7 ≥10 queue refusals and 0 < offered load ≤70% in ≥20 observed adjacent-second intervals during seconds 2–32; relaxed sampling | `runs/submit/claim-camera-drops/` | **Won egg 9 · Traffic · The microburst**. 164 points; +8, medium |

Won: eggs **1, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20**:
16 recorded wins, **164 of 200 points**, **25 of 30 claims used** (5 remaining).
Remaining eggs: 2, 3, 4, 5.

Claim 25 is confirmed by the user’s Nov 8, 11:24pm screenshot and identification
as camera drops. Egg 9, Traffic, The microburst added 8 points (medium).
The Downloads pair matches the archived relaxed build byte-for-byte; the
screenshot itself does not identify hashes. See `runs/submit/claim-camera-drops/`.
This confirms the camera-drop symptom matched an egg; the older failed claims
do not establish which stricter predicates caused their failures.

Claim 24 is confirmed by the user's Nov 8, 10:47pm screenshot. The Downloads
Steam pair matches the preserved simple-validation package and the local
claim archive byte-for-byte. The screenshot identifies the win but does not
display uploaded hashes. Egg 6 added 16 points, establishing hard difficulty.

Full user-supplied feedback through C22 is archived verbatim in
`submissions/feedback-2026-11-08.txt`; it agrees with the recorded outcomes
through C16. C17–C22 replies establish wins, scores and claim numbers, but
not uploaded hashes or which local detector versions were submitted.
The older outcome-only C18 record is superseded by the full reply.
Fortnite is now confirmed won at C22; the temporary Fortnite note's C12
attribution is contradicted by the full history (C12 won no egg).

Claim 23 is confirmed by the user's Nov 8, 10:32pm screenshot: no new egg,
140 points. It followed the Sync version 4 Downloads handoff in this
conversation. The Downloads files match the prepared pair and the archived
`switch.wasm` / `detect.wasm`; the screenshot does not independently identify
the uploaded files or hashes. The local passing tests remain recorded, and
the feedback supplies no reason for the hidden-test failure.

Claim 8 is confirmed by the supplied Canvas screenshot. Downloads
`switch8.wasm` / `detect8.wasm` match the packaged egg 27 files byte for
byte (SHA256SUMS), built at 1a461ce. The server named the won egg
**Traffic · The shuffle**; the detector measures symmetric delay on 13-14.
The reply does not establish the underlying mechanism beyond that win.

Claim 9 is confirmed by the supplied Canvas screenshot and the user's
identification of this Login claim. Its Downloads pair matches the saved
SHA256SUMS; the screenshot does not independently display file hashes.
The older egg-32 PR #21 is superseded by this winning implementation.
Original uncommitted-build provenance is retained in BASE_COMMIT and
SOURCE.tar.gz, and the exact reply is in RESULT.txt.

Claim 10 is the reply the user pasted after sending
`runs/submit/claim-egg34/` (built from 2c983bd). It re-claims C3's
traffic: Mapper's ladder was the egg, and C3's rule (any TTL of 8 or
under at S4) said yes to its near misses.

Claim 11 is the reply the user pasted after sending
`runs/submit/claim-egg29/` (built from b5da286). It said true on both
truth runs and 69 of 69 on worlds/lossy, yet matched no egg: the
shallow queue on S6->S7 is either background, or an egg whose claim
runs differ from our worlds.

Ready, not sent (local egg, PR): 33, the customer reading of the same
S6->S7 evidence, one camera acked under 2/3 (#27).

Claim 12 is confirmed by the full server feedback pasted by the user on
Nov 5, 2026 (reply timestamp 1:45pm): no egg won, claim 12 of 30, 72 points.
This supersedes the earlier outcome-only report. The reply does not explain
why the detector failed or identify uploaded binary hashes. The packaged
WASMs, checksums, source snapshot and local validation remain preserved in
`runs/submit/claim-bottleneck/`.

Claim 13 is confirmed by the user-supplied Canvas screenshot. Egg 16 added
16 points (72 -> 88), so it is hard. The archived binaries match the verified
Downloads wireloss pair; the screenshot itself does not show file hashes.
The source, artifacts and validation are preserved with this change.

Claim 14 is confirmed by the user-supplied Canvas screenshot at 3:04pm.
Egg 1 added 4 points (88 -> 92), so it is easy. The archived binaries match
Downloads `netflix-side-claim/switch-netflix-side.wasm` and
`detect-netflix-side.wasm`; the screenshot itself does not display hashes.
The result confirms the egg win, not every inferred threshold or packet-level
interpretation. The exact WASMs, source snapshot and checksums are preserved.

Claim 15 is confirmed by the user-supplied Canvas screenshot (4:52pm): no
new egg, 92 points. The screenshot does not identify its detector or uploaded
files; the feedback is preserved without guessing that attribution.

Claim 16 is confirmed by the same screenshot (10:56pm): Egg 12, Traffic,
Amazon shopping bot. The score increased from 92 to 108, so Egg 12 is hard
(16 points). This conversation supplied the Amazon Downloads pair before the
reply; both files match the archived SHA256SUMS and commit ce9fc84. The
screenshot itself does not show binary hashes. Original WASMs and build/source
snapshots remain unchanged. The win does not establish every threshold as a
necessary hidden condition. The local 60/63 result, including three failures
on the synthetic 4-on/12-off shopper model, remains recorded honestly.
