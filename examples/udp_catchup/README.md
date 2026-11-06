# UDP periodic pause and catch-up candidate

Build and validate: `make check-udp-catchup`. The user reports this claim did
not work; the server reply and claim number have not been recorded locally.
No egg win is established. Truth run 2 shows S2 source `10.42.152.200/32`
repeating `0, 94, 47, 47, 47` UDP packets/s, occasionally 93/46, at 200 B each.
The pattern is already present at host ingress. The logs cannot establish
whether the application or the host link causes it.

## Current rule

Count UDP Data at S2 host ingress, separately by full source IP. Keep the
existing five-way hashmap. No new exact-match lookup table has been added.
The address, host port, size and exact rate are not hardcoded; S2 is a
truth-derived restriction.

Ignore second 0. Search starts 1–14 for **five consecutive five-second cycles**.
Learn N as the median of the 15 normal seconds, requiring **N >= 10 packets/s**.

| Phase | Requirement | Integer bounds at N=47 |
|---|---|---|
| Pause | 0–0.15N | 0–7 |
| Following catch-up | 1.7N–2.3N | 80–108 |
| Three normal seconds | 0.75N–1.25N each | 36–58 each |

**No five-second total check. No heartbeat records or heartbeat requirement.**
The 25 samples in a qualifying window must be known. Missing telemetry is
marked unknown, never treated as zero; gaps outside that window do not reject.
Thresholds remain a hypothesis, not published hidden-grader boundaries.

## Truth evidence versus detector requirements

Rechecked against `runs/submit/run1/team.log` and `runs/submit/run2/team.log`
using `scripts/stress-check.py` (`decode` and `filled`). Both logs decode fully.
Run1's rows below are the S2 **unknown-source UDP bucket**, not an isolated
player. Run2's rows are the identified player's held-counter reconstruction.

| Property | Truth run 1 | Truth run 2 | Current detector requirement |
|---|---|---|---|
| Observation point | S2 host-ingress traffic, aggregated into unknown source ID 0 | S2 host ingress, player `10.42.152.200/32` | S2 host ingress; UDP Data only |
| Identity | Fortnite is outside the 15 recorded ranges; cannot isolate the player | Separately identified exact source IP | Same exact source IP for all five cycles; no literal IP match |
| Ordinary rate N | Approximately 37 packets/s **inferred above background** | 46–47 packets/s | Learn median of 15 ordinary seconds; N >= 10 |
| Pause | Aggregate falls to about 238–240 packets/s outside the later flood; player contribution consistent with approximately 0 | 0 packets/s every fifth second | <=0.15N; at N=37: 0–5; at N=47: 0–7 |
| Following catch-up | Aggregate rises to 313–315; inferred player contribution about 74–77 | 93–94 packets/s | 1.7N–2.3N; at N=37: 63–85; at N=47: 80–108 |
| Three ordinary seconds | Aggregate approximately 275–278; inferred contribution about 37 | 46–47 packets/s each | 0.75N–1.25N each; at N=37: 28–46; at N=47: 36–58 |
| Five-second volume | Approximately 5N after subtracting estimated background; not independently isolated | 233–235 packets in the seven complete cycles shown below | No separate cycle-total requirement |
| Order and persistence | Dip then rebound at seconds 0/1, 5/6, etc.; still visible amid extra traffic at 15–29 | Seven complete cycles during 0–34; further pause/rebound at 35/36 | Five consecutive cycles (25 seconds), searching starts 1–14; excludes second 0 |
| Packet size | First dip-to-rebound increase: 74 packets and 14,800 bytes, consistent with a 200-byte component | 200 bytes per player packet | No packet-size restriction |
| Measurement completeness | Aggregate pattern is evidence only; no per-player capture | All 39 S2 traffic seconds present, but values use the old held-counter policy | All 25 samples in the chosen window must be known; unrelated gaps are allowed; corrupt records still reject |
| What this establishes | Consistent lower-rate analogue, **not** an independently identified player or detector pass | Identified repeated shape, **not** proof of buffering | Detect the observable shape; the underlying cause and hidden egg definition remain unconfirmed |

The concrete per-second counts are:

| Seconds | Run1 unknown-source UDP packets/s | Run2 player UDP packets/s |
|---|---|---|
| 0–4 | 240, 314, 275, 277, 275 | 0, 94, 47, 47, 47 |
| 5–9 | 238, 313, 277, 275, 275 | 0, 94, 47, 46, 46 |
| 10–14 | 238, 315, 275, 276, 278 | 0, 94, 47, 47, 47 |
| 15–19 | 2239, 2314, 2275, 2276, 2275 | 0, 93, 47, 47, 47 |
| 20–24 | 2239, 2313, 2276, 2276, 2276 | 0, 94, 47, 47, 47 |
| 25–29 | 2237, 2314, 2276, 2276, 2271 | 0, 94, 47, 47, 47 |
| 30–34 | 239, 315, 275, 276, 275 | 0, 94, 46, 47, 47 |

Run1's additional approximately 2,000 UDP packets/s during 15–29 masks the
relative amplitude but does not erase the five-second dip/rebound. Subtracting
an estimated background is explanatory analysis, **not** part of the detector.
Neither original truth log is in this candidate's exact-counter format, so
these comparisons must not be described as executing the new detector on truth.

## Capture and unchanged hashmap

Only S2 installs accounting and names itself logging switch. Every matching
packet is counted in TinyVM, with no accounting punts or network reports.
There are 320 exact-key slots, five ways per low-six-bit `(IP+1)` bucket.
Keys never change or evict. A sixth distinct key marks the bucket bad, and
all profiles from that bucket are excluded. This deliberate collision limit
remains unchanged at the user's request; the exact-table experiment was reverted.

The controller samples cumulative counters once per second on absolute
boundaries and retains 39 deltas. A skipped timer or unavailable counter array
leaves unknown samples. The first read after a gap also spans multiple seconds
and is unknown; it supplies the new baseline for the next complete interval.
A new source's earlier samples are zero only where complete snapshots proved
it had not appeared. Other earlier samples remain unknown.

Counter resets, changed keys, count overflow, nonmonotonic timer timestamps,
and more than 16 qualifying sources still invalidate the capture. These are
integrity checks, not traffic-shape requirements. At the final timer, earlier
complete cycles may qualify even if that final counter read is unavailable.
If the final timer itself never runs, no profiles are emitted and detection fails.

At second 39, S2 writes up to 16 matching profiles locally. A negative normally
writes **nothing**; a permanently invalid capture writes one invalid record.
There are no per-second log writes. Maximum log: **16 × 164 = 2,624 bytes**.
An invalid record is 164 bytes. The detector independently repeats the rule.

## Binary format, version 2

Fixed 164-byte little-endian records:
`[magic=0xc5:u8, version=2:u8, kind:u8, end_second:u8, source_ip:u32,
packet_counts:[u32;39]]`.

Kind 1 is a candidate profile at end-second 39; kind 2 rejects the log.
Array index 0 represents the first second; **u32::MAX means unknown**, not
4,294,967,295 packets. A candidate window containing any unknown sample rejects.
The old heartbeat-based version 1 is rejected, so use the matching rebuilt pair.
Empty logs return false. Truncation, invalid headers and conflicting duplicate
profiles reject; exact duplicates and reordered profiles are harmless.

## Validation, artifacts and limits

`make check-udp-catchup` builds both WASMs, runs native tests and the baseline
simulator controls. `make preflight-udp-catchup` also runs resource and close-miss
controls, official other-egg practice worlds, independent packet-trace audits,
and actual-WASM boundary/malformed-log tests. It verifies the Downloads files
against rebuilt hashes, never silently replacing them. Before refreshing
Downloads, the scripts accept `UDP_SWITCH`, `UDP_DETECT` and `UDP_AUDIT_OUT`
to validate staged builds instead.

The raw packet audit is native-only (`--features audit --bin audit`), excluded
from both submitted WASMs. With no heartbeats to mark callback boundaries, it
derives the timer offset from the trace's config-pipe latency and bandwidth,
including serialization of the 72-byte timer command. Absolute one-second
timers then define the raw-ingress bins. Positive profiles' final write times verify
the final boundary. Only known profile samples are compared. An empty negative
log has no profile equality check; raw packets still establish its offered pattern.

Remaining limitations:

- 50/100 ms phase shifts pass; 300/500 ms can smear the one-second pattern and miss.
- A sixth same-bucket key can hide the source. The hashmap is unchanged.
- Another flow from the same IP may mask its pause; another IP is counted separately.
- S2 and the observed pattern may not capture every distinction in the hidden egg.

The local worlds reproduce the observable pattern, not a proven hidden buffering
mechanism. Old truth logs are evidence and cannot validate this new exact-counter
capture end-to-end. Earlier heartbeat-version audit results are historical in
`runs/udp-catchup-preflight/REPORT.md`; current simplified-format results are under
`runs/udp-catchup-simple/`.

Build outputs:

- `target/switch/wasm32-unknown-unknown/release/udp_catchup.wasm`
- `target/detect/wasm32-unknown-unknown/release/udp_catchup.wasm`

Prepared pair and hashes: `runs/udp-catchup-validation/prepared/`.
No claim ledger changes until the actual reply and claim number are available.

Current simplified pair: **182/182 simulator outcomes**, **49/49 WASM boundary/integrity checks**, **6/6 trace audits**, **9/9 native tests**, and **7/7 release detector-only tests** passed. Typical positive: 164 bytes; maximum: 2,624 bytes. See `runs/udp-catchup-simple/REPORT.md`.
