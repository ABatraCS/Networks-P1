# Sync late-start candidate

Hypothesis: **an individual TCP sender at S1 is initially silent for a long
interval, then begins short periodic bursts resembling Sync**. This is a
candidate detector, not a confirmed hidden egg. Its difficulty is unknown.
No claim is submitted by these commands.

**Server result: claim 23, Nov 8, 2026 at 10:32pm — no new egg; 140 points
unchanged.** The reply followed the version 4 Downloads handoff. See the
[claim archive](../../runs/submit/claim-sync-late-start/README.md) and
[exact reply](../../runs/submit/claim-sync-late-start/RESULT.txt). Attribution
to the prepared pair comes from the conversation; the screenshot does not
display file hashes. Local validation passed, but the reply does not explain
the hidden-test failure or prove that the late start is background.

**Current pair: version 4.** Each complete burst must contain **at least 31
packets**. Ignore any final burst cut off at 39 s entirely. Rebuild both WASMs
together; version 1–3 logs are rejected by the version 4 detector.
Complete bursts must be separated by at least **25 zero bins (2.5 s)**.

```sh
make logger-sync-late-start detector-sync-late-start
make check-sync-late-start
make check-sync-late-start-extended
python3 scripts/analyze-sync-late-start.py --decoder-root /path/to/run3-compatible-checkout
```

The last command requires the decoder supporting tag 57, e.g. the existing
`/tmp/networks-fortnite-review-5670e37` checkout. It reads original truth logs
and writes `runs/sync-late-start-validation/TRUTH.json`.

## Evidence and uncertainty

The November 8 analysis completely decoded run2 (50,490 bytes) and run3
(47,295 bytes). Run2 has all 39 S1 traffic seconds. Both Sync customer ranges
have zero data in seconds 0–18, followed by bursts in bins 19/20, 23/24,
27/28, 31/32 and 35/36. Reconstructed burst volumes are 58 and 54 packets.
The first packet is unnumbered; it is still counted as TCP data. Zero-byte
startup announcements are excluded.

Run3's two physical attachment histories cover [18,28) seconds. Their first
nonzero bin is [19.9,20.0); complete bursts occupy eleven bins through 21.0,
then repeat from 23.9 through 25.0. Their exact totals are 64 and 70 packets
per complete burst. A third burst starts at 27.9 and is cut off by the history
limit. These are port aggregates, not proof of exclusive source ownership.
Nominal bin labels are not exact packet arrival times.

**Neither legacy truth log is a compatible full input for the new detector.**
Run2 lacks 100 ms source histories; run3 lacks the initial [0,18) and final
[28,39) fine history. No full truth-log pass is asserted.

Earlier notes called this background because `scripts/make-traffic-worlds.py`
models Sync with `start_ms=20000`. That script is our reconstruction, not the
hidden world definition. It proves that ordinary `Demand::OnOff` can explain
the shape, not that the hidden grader excludes it. The ordinary-configured
control intentionally returns true: identical measured behavior is
indistinguishable here. A different customer with the same behavior at S1 also
matches. The detector cannot establish that a sender was *supposed* to start
earlier, or that it existed before its first measured packet.

## Rule and assumptions

The local S1 logger counts positive-size TCP Data packets at host ingress,
per exact source IPv4 address, in 390 consecutive 100 ms bins over [0,39).
There is no fixed IP, host port, packet size, packet rate, or exact start time.
Fixed S1 placement is an explicit scope assumption. All other switches are
uninstrumented; a matching sender elsewhere is not detected.

### Claim requirements versus truth observations

Run1 below summarizes the historical [run1 findings](../../submissions/run1/FINDINGS.md);
its raw log was not re-audited for this table. Run2 and run3 values come from
the full decodes recorded in [TRUTH.json](../../runs/sync-late-start-validation/TRUTH.json).
Run2 counters are reconstructed per customer range; run3 fine histories are
per physical port. Neither supplies the new logger's full per-source history.

| Property | Truth run 1 | Truth run 2 | Truth run 3 | Exact requirement in this claim candidate |
|---|---|---|---|---|
| Observation point and identity | Sync at S1; one tracked instance and one inferred from untracked traffic | Two Sync customer ranges at S1 | S1 host ports 101 and 102; port aggregates | Count at **S1 host ingress**, grouped by exact source IPv4. Any one qualifying source suffices; no fixed IP or host port. |
| Packet selection | Older notes describe the periodic customer traffic | TCP data, including the first unnumbered packet; zero-byte startup announcements excluded | Positive-size TCP Data in the ingress class | Count every **positive-size TCP Data** packet. Exclude ACKs, UDP and zero-byte announcements. Retransmissions still count. |
| Initial silence / first activity | Notes report silence in seconds 1–18, then activity near 19 s | Zero data in bins 0–18; first packet in bin 19 for both ranges | Covered silence from 18.0 to 19.9 s; first active bin **[19.9,20.0)**. Earlier fine history unavailable | All bins before the first nonzero bin must be covered zeros. First nonzero bin index **100–260 inclusive**: nominal **10.0–26.0 s**. |
| Complete burst width | Appears in two one-second bins; subsecond width unresolved | Each burst occupies two bins: one packet, then 57 or 53 | **11 consecutive active bins**, [19.9,21.0) and [23.9,25.0) | Each complete burst must have **5–15 consecutive nonzero 100 ms bins** (0.5–1.5 s of bin coverage). A zero ends a burst; do not bridge holes. |
| Start-to-start period | Approximately 4 s in the notes | Starts in bins **19, 23, 27, 31, 35** | Starts at nominal **19.9, 23.9, 27.9 s** | Every successive complete burst start must be **35–45 bins** (3.5–4.5 s) after the previous start. |
| Quiet interval between bursts | Notes describe two empty one-second bins | Two wholly empty bins between adjacent two-bin bursts | **29 zero bins** from 21.0 to 23.9 s, then 25.0 to 27.9 s | At least **25 consecutive zero bins** (2.5 s) between complete bursts. |
| Number of bursts | Repeated activity reported; exact count not re-audited | **Five complete coarse bursts** per range | **Two complete fine bursts plus one partial** at 27.9 s | At least **three complete bursts** from the same source. A cutoff-clipped burst does not count. Run3 fine coverage alone is insufficient. |
| Minimum burst volume | Exact totals not re-audited | **58 and 54 packets** per burst | **64 and 70 packets** per complete burst | **More than 30 packets (at least 31)** in every complete burst. The ignored final partial burst has no minimum. |
| Burst-volume consistency | Exact totals not re-audited | **58 packets** per burst for one range; **54** for the other | **64 packets** per complete burst on p101; **70** on p102 | For each complete burst volume `V`, require **3M ≤ 4V ≤ 5M**, where `M` is the upper median of all complete burst volumes. No exact packet count or rate beyond the 31-packet minimum. |
| Continued activity at the end | Final timing not re-audited | Last burst in bins **35/36**, followed by zeros in 37/38 | Fine recording ends at **28.0 s**; later fine activity unknown | **No end-of-run recency requirement.** After at least three qualifying complete bursts, the source may remain silent for the rest of the recording. |
| Burst clipped by the recording cutoff | Not resolved at 100 ms | Not resolved at 100 ms | Only **one packet per port in [27.9,28.0)** from the third burst; the rest is unrecorded | **Ignore the final active run if it touches the 39 s cutoff.** Do not check its width, packet count, start spacing or preceding quiet. Do not count it toward the three complete bursts or include it in the volume median. |
| Sampling and history coverage | One-second counters | All **39 one-second S1 traffic bins** present | **100 covered 100 ms bins** per channel, only **[18,28) s** | The logger must successfully measure each 100 ms interval through 39 s. **Zero means measured and no packets arrived; unknown means a measurement is missing.** A missed measurement disqualifies that source; it is not assumed to be silence. |
| Packet size, peer, delivery and loss | Not established as identifying conditions | Observed data packets are 1,000 B | Fine counts do not by themselves identify packet size or prove delivery | **No size threshold beyond positive size; no fixed peer, ACK requirement, delivery requirement or no-drop condition.** Multiple streams from one source IP combine. |

The 100 ms widths and timestamps above describe counter bins, not exact
packet-to-packet gaps. Run2's two occupied seconds do not imply two seconds
of continuous sending. In run3, the isolated 27.9 s packet is the start of a
cutoff-truncated burst, not evidence that Sync stopped sending afterward.

The 31-packet minimum, 25-bin quiet gap and unconditional exclusion of a
cutoff-clipped final burst implement the user's revised requirements. Other thresholds above are
hypothesis choices. A positive classification means
the observed shape satisfies this rule; it does not prove hidden-egg identity.

## Measurement and resource limits

**Sampling frequency: nominally 10 Hz (one snapshot every 100 ms).** The data
plane counts every matching packet continuously; the controller differences
those cumulative counters into bins. This is not one sampled packet per tick.
Callbacks align to 100 ms simulation-time boundaries with configuration delay;
missing intervals remain unknown.

**File-write frequency is different:** the logger retains the bins in memory
until the 39 s cutoff, then writes complete qualifying source histories in
batches of at most four profiles per 100 ms callback, normally finishing by
39.7 s. It does not append one log record every 100 ms throughout the run.

The logger reuses the tested five-way, 64-bucket exact-key counter design from
`udp_catchup_100ms`. It holds 320 source keys without eviction. A sixth source
in a bucket invalidates every source in that bucket. Separate sources never
combine to manufacture a late start; multiple streams sharing one source IP
do combine and can mask the silence. TCP retransmissions count as Data packets.

A complete counter snapshot before a source first appears establishes its
earlier zero bins. Skipped callbacks, missing counter arrays, or an incomplete
interval stay unknown. Counter decreases and changed/invalid keys invalidate
the log. Reports and punts are not used, so source measurements do not depend
on downstream report transport or packet delivery.

Each record is 789 bytes:

```
magic 0x53:u8 | version 4:u8 | kind:u8 | cutoff_tick 390:u16 LE |
source_IP:u32 LE | counts:[u16 LE;390]
```

Kind 1 is a positive source profile; kind 2 invalidates the whole log. Count
65535 represents unknown. The controller uses u32 counts and refuses an
unencodable qualifying count instead of clamping it. The detector independently
reruns the rule. It rejects truncation, incompatible headers, conflicting
duplicates, invalid records and more than 16 distinct profiles; exact duplicate
records are allowed. Empty negative logs return false.

| Resource | Bound |
|---|---:|
| Controller history payload | 320 × 390 × 4 = 499,200 B |
| Candidate profile | 789 B |
| Maximum positive log | 16 × 789 = **12,624 B** |
| Invalid marker | 789 B |
| Log payload per callback | At most four profiles = 3,156 B, plus action envelopes |

Histories freeze at 39 s. Classification processes at most 64 sources per
callback before writing anything. Final records drain four per callback,
normally finishing by 39.7 s. Serialized actions are tested against the
4,096-byte limit. Severe final callback delays can prevent a profile reaching
the log; no arbitrary-delay guarantee is made.

## Validation and artifacts

`scripts/check-sync-late-start.py` records same-author labeled worlds before
running them. These are hypothesis controls, not independently authored worlds
or recovered hidden tests. They include two loads (1.0/1.5), rate/address/phase
changes, early starts, a mid-run pause, late steady traffic, short delays,
one/two bursts, different recurrence, UDP, wrong placement, same-source early
activity, two candidates, collisions and 16/17-profile capacity edges.
Unrelated link failures/delays and active distractors remain present.

The native trace audit reconstructs source ingress from simulator packet events
and compares every emitted bin, including the initial zeros. It is distinct
from the detector-label checks. Negative empty logs have no emitted-bin audit.

Historical **version 1** validation, November 8, 2026: **56/56 simulator cases, 16/16 actual-WASM format
checks, 4/4 raw-trace audits (7,410 bins), 6/6 native switch/rule tests, and
4/4 release detector-only tests passed**. `make check-sync-late-start` completed
successfully on that build. Version 2 validation is recorded separately below. During development the audit helper initially
expected the older catch-up format header; this was corrected before the
successful trace audits. No expected world labels were changed to fit results.

Current version 4 validation output: `runs/sync-late-start-v4-validation/RESULTS.json` (WASM hashes,
simulation/format results and raw-trace audits), `TRUTH.json` (retrospective
evidence), generated worlds, and per-case execution output. `--audit-only`
can refresh trace audits only if the WASMs still match the recorded hashes.

Build products:

- `target/switch/wasm32-unknown-unknown/release/sync_late_start.wasm`
- `target/detect/wasm32-unknown-unknown/release/sync_late_start.wasm`

Prepared copies and provenance belong under
`runs/sync-late-start-v4-validation/prepared/`, outside the submitted-claims ledger.
Create a package after successful validation with
`python3 scripts/package-sync-late-start.py`; it checks WASM hashes and retains
earlier packages rather than overwriting them.
No previous claim binaries or ledgers are modified for this candidate.

## Expanded adversarial tests

`scripts/check-sync-late-start-extended.py` keeps current version 4 results in `runs/sync-late-start-v4-extended/`. Original
version 1 evidence in `runs/sync-late-start-extended/` and the original prepared
package remain intact.

Historical **version 1** results, November 8: **56/56 additional simulator runs, 663/663 additional
actual-WASM log cases, and 5/5 trace audits passed**. The audits checked 1,950
emitted bins and confirmed 130 candidate packets lost on the wire and 250
candidate packets refused by the congested queue in their respective worlds.
Those version 1 WASM hashes match the original prepared package. Historical tool/source hashes are in
`runs/sync-late-start-extended/PROVENANCE.json`.

The additional 28 worlds run at both 1.0 and 1.5 load. They vary the initial
delay around both boundaries, burst width, recurrence at/just outside its
limits, timing jitter, missing cycles, volume changes, packet sizes and seed.
They also test alternating sources, alternating destinations, early UDP from
the same IP, continuous TCP from that IP, downstream wire loss, link outage,
and actual queue contention alongside both early and late sources.

The 663 encoded-log cases cover every missing-bin position, every possible
single packet before the nominal first burst, subsecond starting phases,
exact integer volume boundaries, complete/partial bursts, malformed headers,
truncation, record ordering, duplicate capacity, extreme exact counts and
IPv4 endpoints. Expected answers are recorded before execution. An extra
packet in the immediately preceding bin still matches: it simply extends the
first qualifying burst to eleven bins. This is an intentional positive control.

These tests describe the chosen behavior, not an independently established
hidden-egg definition. In particular:

- Changing destination while keeping the same source still matches. The rule
  does not establish one stable peer or one transport connection.
- Alternating source IPs cannot manufacture one source's qualifying cadence.
- Downstream loss/congestion does not erase already observed host ingress.
  Raw trace audits check both count accuracy and nonzero candidate-specific
  `WireLoss`/`QueueFull` events, so those fixtures must exercise real drops.
- Nominal source start times and snapshot-bin start labels differ by the
  timer/configuration delay. World tests use a 50 ms margin; integer-bin tests
  verify the detector's exact inequalities.

The first extended attempt included an unsupported 1,400-byte side-flow packet;
the simulator caps this fixture at 1,000 bytes. The intended packet-size
variation was repaired to 900 bytes. `ATTEMPT1.txt` preserves that execution
failure. No classification label was changed to fit a detector result.

## Version 2 validation

Validated November 8: **116/116 simulator runs, 687/687 actual-WASM log tests,
9/9 raw-ingress audits, 7/7 native switch/rule tests and 5/5 release detector-only
tests passed**. Results are in `runs/sync-late-start-v2-validation/RESULTS.json`
and `runs/sync-late-start-v2-extended/RESULTS.json`. Both reports identify the
same version 2 WASM pair. Version 1 artifacts and results remain archived.

The version 2 suites include strict 30/31-packet boundary tests and final
cutoff-clipped runs that have too few packets, excessive width, unusual
spacing or insufficient preceding quiet; all such final runs are ignored.
Two complete bursts plus an ignored tail still fail the three-burst minimum.
Missing counter snapshots still disqualify a profile, including in the tail.

The `rate20` and repaired `rate30` expectations now differ by load: their 1.0-load
bursts fail the new minimum, while their 1.5-load bursts exceed 30 packets.
The 16/17-source resource controls now use 50 packets/s so their bursts
continue to qualify and exercise the same capacity limit. These expectation
changes follow the user's revised requirement, not adjustments to hide failures.

The first nominal 30 packets/s fixture actually emitted 31 packets per burst,
verified against raw ingress (`rate30-fixture-audit.json`). Its expected-negative
label therefore failed correctly. The repaired fixture uses a 990 ms emission
window to exclude that extra endpoint packet; the expected answer is unchanged.
`runs/sync-late-start-v2-validation/first-pass/` preserves the initial results.
The exact encoded-log tests separately require 30 to fail and 31 to pass.

## Version 3: longer quiet gap

The minimum between **complete** bursts is now **25 zero bins (2.5 s)**.
Truth run 3 shows 29 zero bins, so its measured quiet intervals still satisfy
this condition. A cutoff-clipped final burst remains ignored entirely.

New tests distinguish 24 bins (reject), 25 (accept), and 26 (accept), including
a source with just one too-short gap among otherwise qualifying bursts. The
3.5-second-period simulator control now rejects: its 11 active bins leave only
24 zero bins. Added 3.6- and 3.7-second-period controls provide 25 and 26 quiet
bins respectively. This label change follows the new requirement.

Version 3 results are stored separately in `runs/sync-late-start-v3-validation/`
and `runs/sync-late-start-v3-extended/`. Earlier prepared pairs remain intact.

Validated November 8: **120/120 simulator runs, 690/690 actual-WASM log tests,
9/9 raw-ingress audits, 8/8 native switch/rule tests and 6/6 release detector-only
tests passed**. The new 24-bin negative and 25/26-bin positives all passed.

## Version 4: no required activity near the cutoff

Removed the rule that the last complete burst must start within 4.6 seconds
of the 39-second cutoff. Three qualifying bursts can occur earlier and be
followed by measured silence through the rest of the run. The 31-packet
minimum, 25-bin inter-burst quiet gap, recurrence/width/volume checks and
full measurement coverage still apply. A cutoff-clipped active run remains
ignored, and two complete bursts still do not suffice.

New positive controls send only three or four complete bursts and then stop,
including three early bursts ending near 19 seconds. The native and encoded-log
tests contrast these with a source stopping after only two bursts. Results and
new prepared binaries are stored under `runs/sync-late-start-v4-validation/`
and `runs/sync-late-start-v4-extended/`; older packages are preserved.

Validated November 8: **126/126 simulator runs, 694/694 actual-WASM log tests,
10/10 raw-ingress audits, 9/9 native switch/rule tests and 7/7 release
detector-only tests passed**. Three/four-burst sources followed by terminal
silence passed; two-burst sources still rejected.
