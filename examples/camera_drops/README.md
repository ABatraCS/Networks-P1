# Camera drops despite low average load

**Rule: S6 → S7 has ≥10 queue drops while average offered load is ≤70%, in at least 20 measured intervals within seconds 2–32.**

**Won Egg 9 · Traffic · The microburst — claim 25, Nov 8, 2026 at 11:24pm.**
Score **156 → 164**, so the egg is **medium (+8)**. The submitted relaxed pair
is preserved in [the claim archive](../../runs/submit/claim-camera-drops/README.md),
with [the exact reply](../../runs/submit/claim-camera-drops/RESULT.txt).
Attribution follows the user’s identification and the verified Downloads handoff.
The win establishes the egg match, not a particular queue-depth explanation.

## Detector criteria vs. truth runs

| Exact detector criterion | Truth 1 | Truth 2 | Truth 3 |
|---|---|---|---|
| **Direction: S6 → S7**, port learned from keepalives | S6 p2 → S7 | Same | Same |
| **Window: snapshots at 2–32 s**; use adjacent observed seconds and actual elapsed time | Drop counts available for all 30 seconds | Same | Same; host-byte totals only every 4 s |
| **≥10 queue drops per qualifying interval**, excluding report-queue drops | **30/30** seconds meet the drop threshold | **30/30** | **30/30** |
| **Offered load >0% and ≤70%** of advertised capacity in the **same interval** | Received-load proxy: **15.68–20.72%** across recorded drop seconds; exact offered series unavailable | Received-load proxy: **16.32–21.36%**; camera-only offered mean **26.92%** over 39 s; exact all-traffic offered series unavailable | Camera-only offered mean **27.70%** over 36 s; exact all-traffic offered series unavailable |
| **≥20 observed intervals satisfy BOTH drops and load**; not necessarily consecutive | Drop threshold passes; joint offered-load criterion **not fully verifiable** | Same | Same |
| **Missing snapshots and late callbacks allowed.** Skip gaps and intervals with counter resets or port/capacity changes; still require ≥20 qualifying intervals | Older log format; not a replay of the new detector | Same | Same |

Load is `8 × offered bytes / actual elapsed seconds / advertised capacity`.
No latency or burst threshold is used. There is no 20 ms callback deadline and no
requirement for all 31 snapshots. A missing interior snapshot removes the two
intervals touching it; a multi-second gap is not counted as a one-second interval.
Malformed records and inconsistent or unordered timestamps still reject.

All three raw logs fully decoded: 64,509 / 50,490 / 47,295 bytes.
Historical received rates and camera-only offered means support the premise;
they do not prove the new all-traffic offered-load criterion passes.

These thresholds are chosen for this candidate, not supplied by the assignment.
The 10-drop floor excludes tiny incidental losses; 20 seconds excludes brief episodes.

“Offered” counts bytes **before queue admission**, including packets subsequently dropped.
It includes every host and transit flow headed onto the link, both data and ACKs.
Using only successfully received bytes could make heavy loss look like spare capacity.
Locally generated keepalives bypass this counter (about 0.005 Mbit/s at a 100 ms period).
The refusal counter includes non-report control traffic, so it is not a per-camera drop count.

There is no burst measurement, latency limit, sequence check, per-camera fairness test,
or claim that the link is uncongested within a second. Ordinary burst congestion can match.

## What else could match?

| Other behavior | Evidence / effect on this rule |
|---|---|
| S12 → S13 breathing link | The only other reported queue-dropping direction in all three truth logs: **2,361 / 2,307 / 2,323** refusals. Low-load phases can resemble the cameras. Excluded by link identity. In truth 1/2, only 15/16 of the 30 seconds meet the received-load proxy plus ≥10 drops. |
| S11 ↔ S12 leaky link | Wire loss without queue refusals in truth; fails the drop predicate and is elsewhere. |
| Saturated camera link | Offered average above 70% fails even if many packets are dropped. |
| Normal-sized queue overflowing during camera bursts | **Matches** if its one-second average stays low. This rule intentionally does not distinguish queue depth. |
| Another flow, reduced actual capacity, or shared-buffer contention on S6 → S7 | **Can match.** The rule identifies the link symptom, not its cause or the losing customer. Capacity is the startup advertisement, not a measured changing capacity. |

Run3 reports no other queue refusals within its coverage; S5 is unobserved at seconds 30–33.
Sources: [run2 camera findings](../../runs/submit/run2/CAMERA_FINDINGS.md),
[run3 drop audit](../../runs/submit/run3/drop-analysis/FINDINGS.md).

## Compared with failed claim 11

| Criterion | Earlier claim 11 | Current detector |
|---|---|---|
| Direction | S6 → S7 | S6 → S7 |
| Drops in a qualifying interval | **≥60 non-report queue drops per second** | **≥10 customer-queue drops per approximately one-second interval** |
| Load in that same interval | **Received load <70%** of advertised capacity | **Offered load >0% and ≤70%** of advertised capacity, including later-dropped bytes |
| Required qualifying intervals | **≥75% of observed seconds AND ≥8 seconds** | **≥20 observed qualifying intervals**; missing intervals do not lower this threshold |
| Measurement window | Available logged seconds | **Seconds 2–32**; missing snapshots allowed, no 20 ms deadline; use actual elapsed time |
| Keepalive latency | **Maximum p99 across nonempty windows <25 ms**; no samples did not veto | **No latency threshold** |

The current rule removes the queue-depth assumption, lowers the drop floor,
measures offered bytes locally, and tolerates missing or delayed snapshots.
Claim 12's unequal-camera-delivery rule also failed; this version allows both
cameras to lose equally, as truth 3 shows. Neither earlier reply diagnoses the failure.

## Short validation and build

```sh
make -C examples/camera_drops check
make -C examples/camera_drops audit
python3 scripts/analyze-camera-drops.py --decoder-root /tmp/networks-fortnite-review-5670e37
```

Six actual logger/detector WASM simulations: two positives (shallow and normal queue),
four negatives (smooth cameras, breathing elsewhere, sustained overload, loss elsewhere).
**6/6 passed**, plus **5 native boundary/integrity/assembly tests** and **3 detector-WASM checks**
for a missing snapshot, 250 ms late callbacks, and too few measured intervals.
One full-trace audit checked all 31 offered-byte and 31 queue-refusal counters
within 100 microseconds of event ordering; no log writes were refused.
The worlds are existing local models, not hidden tests or independently authored new cases.
Their old egg29 labels remain unchanged; run20 is explicitly positive for this broader
symptom although negative for the old shallow-queue hypothesis.

Each complete log is **31 × 44 = 1,364 bytes**. S6 logs locally; no report traffic is sent.
The source uses one 256-slot byte counter array and one one-second timer at S6.

Build outputs:

- `target/switch/wasm32-unknown-unknown/release/camera_drops.wasm`
- `target/detect/wasm32-unknown-unknown/release/camera_drops.wasm`

Results and truth inventory: `runs/camera-drops-validation/` at the repository root.
The prepared upload pair is in `runs/camera-drops-validation/prepared-relaxed/` as
`switch.wasm` and `detect.wasm`, with checksums and a source snapshot.
