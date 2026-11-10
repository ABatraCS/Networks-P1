# Remaining recording decisions: evidence and recommendations

2026-11-07. Historical decision evidence: the recommendations and hypothetical
budgets below predate the implemented profile. The current design and
`examples/our_logger/TEST_RUNS.md` supersede its implementation status.

I re-decoded both original truth logs, ran eight focused TCP controls through
the unchanged run3 WASM, rebuilt a direct experiment using the actual FlowEngine,
and measured hypothetical counter additions with the real timer serializer.

![Decision evidence](decision-evidence/decisions.svg)

## Subsequent user choices

The user approved directional general ACK totals, **20 seconds** for Fortnite,
a **five-second early camera reference**, the late-flood pair reservation and
existing port/TTL counters. See the design's approved-recording section for the
implemented requirements. The recommendations below are the original options;
the duration choice supersedes the recommendation to retain 39 seconds. The user
subsequently chose raw sequence counts without an echo threshold. The 20-second,
pause-qualified Fortnite capture with no additional punts was reconfirmed.

## Echo threshold options

Use **four-second windows** and report `equal-to-highest / TCP data sends` for
an eligible TCP attachment. Keep below-highest separately. The following ranges
come directly from eight collector windows, [4,8) through [32,36), per control:

| Control | TCP data sends per 4 s | Equal-repeat fraction range |
|---|---:|---:|
| Healthy, no echo | 528 | 0% |
| Echo | 1,056 | 50% |
| Echo + 30% loss | 1,056 | 42.14–43.47% |
| Echo + 150 ms reverse delay | 1,056 | 25.85–26.42% |
| No echo + 30% loss | 528 | 16.10–21.40% |
| No echo + 60% loss | 528 | 37.69–39.96% |
| No echo + 150 ms reverse delay | 528 | 0.95–1.33% |
| No echo, 5 packets/s + 30% loss | 20 | 25–55% |

For a possible screening rule, require **at least 200 TCP data sends per window**
and **three consecutive qualifying windows (12 seconds)**. Both gates are
proposals, not user-approved thresholds. Under that rule:

| Equal-repeat threshold | What these controls flag | What they miss or confuse |
|---|---|---|
| **25%** | All three echo controls | Also flags severe 60% loss without echo |
| **40%** | Healthy echo and echo with 30% loss | Misses echo with delayed ACKs; severe-loss control reaches 39.96%, so the observed separation is narrow |
| **45%** | Healthy echo | Misses both impaired echo controls |

Each flagged case qualifies in all eight measured windows, so these outcomes
also hold for the proposed three-consecutive-window requirement. The volume gate
excludes the slow non-echo control; it necessarily also excludes slow real echoes.
These are screening tradeoffs, not proof of mechanism. In these isolated controls
basic traffic deltas equal TCP data sends after startup. In mixed traffic, use
actual TCP-data counts rather than aggregate packets, and mark interpretation
ambiguous when the existing port-only sequence state mixes protocols/streams.
No threshold is installed or used to suppress logged evidence.

Source: `vault.*.collector.windows` in the committed
[evidence JSON](results/2026-11-07-decision-evidence.json). Percentages are rounded
for display; threshold comparisons use exact counts.

## Recommended choices

| Decision | Recommendation | Evidence that changes the choice |
|---|---|---|
| General ACK visibility | Add cumulative ACK packet counts in both directions per app attachment; reuse existing ingress TCP/UDP counters where useful. Keep detailed histories limited to selected apps. | Truth2 Fastly sends ACKs for incoming data but has no identified ACKs returning for its own responses. Aggregate counters erase that directional distinction. Serialization has room for a modest counter addition, not an indiscriminate protocol matrix. |
| Echo versus retransmission | Keep equal-to-highest and below-highest separately, with traffic volume and time windows. Do not adopt a universal 40% equal-repeat threshold. | Echo plus delayed ACKs produces only 26% equal repeats; a slow non-echo loss control produces 43%. |
| Fortnite duration | Keep current 39 s when affordable; 20 s is a viable budget fallback, not a needed extension. Test recovery of volume, not silence alone. | Truth2 first20 s is 937 packets versus940 baseline; ordinary on/off is752. Seven full truth2 cycles each recover99.1–100% of nominal volume. |
| Camera duration | Keep the existing sample for response-to-loss analysis. If per-camera19 s attribution matters, add an early sample rather than merely extending the late sample to20 s. | Both truths already have exact19 s repetition in raw shared-link bytes/drops. An early/late pair of windows can attribute that pattern with far fewer bins than a whole-run trace, but requires earlier IP binding. |
| Late flood pairs | Protect a small late-UDP association sample inside the existing4 KiB budget if fan-in matters; do not enlarge the entire table first. | Destination and all32 source mappings survive the flood replay, but0/32 UDP associations do. Marginal counts cannot determine which source sent to which destination. |
| Nonzero transport ports | Keep the cheap boolean packet counts; defer a full port-number set unless a positive is found. | Public app generation leaves ports unset; native positive tests cover classification, but current replay worlds provide only zero controls. Old truth logs do not establish that ports were zero. |
| Reporting completeness | Implement the already approved periodic summaries before spending the final truth run. Require honest cutoffs, not exact final-second delivery. | Under pressure, final-only TTL/port counters disappear entirely even when most earlier traffic is usable. Larger log storage alone does not repair transport loss. |

## 1. ACK counts: useful, but start with the small version

The original truth2 log is **50,490 B**, fully decoded. Its reconstructed
local-endpoint traffic contains:

| Endpoint | Data sent | Data offered toward endpoint | ACKs sent | ACKs offered toward endpoint |
|---|---:|---:|---:|---:|
| Fastly | 3,354 | 3,354 | 3,354 | no identified row |
| Cloudflare users | 17,074 | 17,072 | no identified row | 17,073 |
| Vault | 5,128 | — | — | 5,099 |

These are held traffic reconstructions, not packet ledgers. “No identified row”
is weaker than proven absence because old address mapping/reporting was lossy.
Nevertheless, the direction matters: Fastly **does send ACKs** for requests;
the question is about ACKs returning for its responses. Do not turn this into
“Fastly never ACKs.” `App::deliver` ACKs numbered TCP data but not unnumbered
replies; the harness can give a planted observation copy synthetic sequence
metadata without changing what the receiving app sees. Thus no-returned-ACK
traffic need not be loss or an egg.

The current basic counters cannot preserve this distinction. Two extra ACK
packet counters per app attachment (ingress and offered host egress) would.
For16 app slots, that is32 counters. Their cumulative summaries can use the
approved periodic refresh/cache scheme. Existing source TCP/UDP counters can
help interpret source protocol mix without automatically adding a full matrix.
Sync separately gets the approved short class-separated history.

**Measured input-size probe**, at existing21-bit packet-counter stress values:

| Hypothetical appended packet counters | Serialized timer input | Headroom to4096 |
|---:|---:|---:|
| 0 | 3,841 B | 255 B |
| 16 | 3,889 B | 207 B |
| 32 | 3,937 B | 159 B |
| 48 | 3,985 B | 111 B |
| 64 | 4,033 B | 63 B |
| 80 | 4,081 B | 15 B |
| 96 | 4,129 B | exceeds by33 B |

Global ACK counters plus a conservative16-counter Sync addition correspond to
48 appended counters. Reusing counters could lower that cost. These are **actual
serializer measurements of hypothetical arrays**, not an implemented pipeline
or proof of instruction/stage/fuel feasibility. Do not aim for the15-byte margin
case. Bytes/class counters, wider values and output actions need their own budget.

Evidence: [counter probe](decision-evidence/counter-budget.txt),
[resource test](../../examples/our_logger/src/run3_discovery.rs),
[packet ACK behavior](../../src/app.rs), and the truth totals in
[the evidence JSON](results/2026-11-07-decision-evidence.json).

## 2. Vault: what eight real WASM controls establish

The new worlds retain the15-switch topology and attachment ordering but disable
other application traffic and original plants. Vault is the only active source:
TCP,500 B,132 packets/s (5 packets/s for the slow control). Healthy, wire-loss,
echo and reverse-delay variants change one mechanism at a time. The loss link
is S3–S2; delayed ACK cases add150 ms in the reverse direction. These are isolated
mechanism controls, not high-load replicas of the hidden network.

All values below come from **collector records**, through the39 s measurement
cutoff; the zero-byte announcement is removed from the data-send denominator.

| Control | Data sends | Equal-to-highest | Below-highest | Equal fraction |
|---|---:|---:|---:|---:|
| Healthy TCP | 5,149 | 0 | 0 | 0% |
| Echo, healthy | 10,298 | 5,148 | 0 | 49.99% |
| No echo,30% wire loss | 5,149 | 919 | 1,791 | 17.85% |
| No echo,150 ms reverse delay | 5,149 | 57 | 2,515 | 1.11% |
| Echo plus30% loss | 10,298 | 4,383 | 2,104 | 42.56% |
| No echo,60% loss | 5,149 | 1,945 | 2,381 | 37.77% |
| No echo,5 packets/s plus30% loss | 196 | 84 | 0 | 42.86% |
| Echo plus150 ms reverse delay | 10,298 | 2,689 | 5,030 | 26.11% |

A single “any repeat” count is especially misleading: healthy echo and delayed
ACKs both yield roughly50% repeated observations, with different equal/below
composition. Even the equal fraction is not a universal discriminator. The slow
control also explains why minimum-volume/rate conditions matter, but does not
prove the historical candidate's proposed thresholds are correct.

Seven cases pass the broad replay audit. The slow case has **no numerical or
integrity error and no missing required coverage**, but remains `pending` because
the generic auditor expects camera data; a5-packet/s source does not qualify.
Its recorded basic/repeat counters were checked against the independent oracle.
Do not report the whole eight-case matrix as a pass. No fuel/trap failure occurred.

Truth evidence remains narrower than these controls: Vault has two500 B
zero-sequence TCP data packets at startup in truth2; its peer records two40 B
ACKs. Ordinary Cam-B/Steam have one initial data packet. Truth1's combined record
also supports two initial data copies. That is suggestive startup evidence,
not a measured whole-run duplicate fraction. The old logger cannot supply the
missing later sequence history retroactively.

**Decision:** preserve current cheap equal/below counters and periodic windows.
Validate attribution to a single app attachment. If a third truth run still
leaves the mechanism ambiguous, a small timestamped packet-sequence sample can
be considered; do not spend unbounded punts on every duplicate. TinyVM100 ms
bins alone cannot distinguish immediate echo from a retry whose learned timeout
can be below100 ms. Multi-IP destinations share one app sequence stream; an exact
IP-pair key would split that stream incorrectly. Protocol mixing on the same
physical attachment remains the previously accepted limitation.

Reproduce using [the focused driver](../../scripts/run3-decision-replays.py);
full audits/world/tool hashes are included in the evidence JSON. The source
hash files retain the original driver versions used for both capture batches.

## 3. Fortnite: duration versus the actual discriminating observation

Fresh decoding of truth2 gives this first20-second sequence for the player:

```text
0,94,47,47,47 | 0,94,47,46,46 | 0,94,47,47,47 | 0,93,47,47,47
```

That is **937 packets**, compared with **940** at47 packets/s. Seven complete
five-second cycles contain235,233,235,234,235,235,234 packets. The first35 seconds
contain1,641 versus1,645 baseline. Run1 does not identify the player separately;
its aggregate S2 pattern corroborates timing but cannot establish the same /32.
These counts are the old logger's explicit/held reconstruction, with the limits
recorded in the earlier candidate investigation.

The newly rebuilt experiment imports **the actual current `src/flow.rs`**:

|35-second control|Packets|Five-second pattern|
|---|---:|---|
|Constant demand|1,645|47,47,47,47,47|
|Ordinary4-on/1-off|1,316|0,47,47,47,47|
|Periodic `paused_until`|1,316|0,47,47,47,47|

The public pause mechanism suppresses demand; it does not retain and release
missed UDP packets. Calling that plant a catch-up positive would test the wrong
behavior. A controlled buffered-release observer or deliberately scheduled
excess burst would be a separate hypothesis, and should be labeled as such.
Counts alone cannot prove which of those mechanisms causes recovered volume.

**Decision:** retain the current39 s selected history unless total-log pressure
forces a reduction. It costs approximately629 B per stream in current20-bin
chunks, versus320 B for20 s, before network envelopes. Twenty seconds is a
reasonable fallback: it spans four nominal periods and at least three complete
cycles with arbitrary phase. The key tests are quiet duration, excess afterward,
cycle-volume recovery and repeated-sequence behavior, using logarithmic bounds.
More duration does not repair aggregation across multiple hosts on one port;
record the source-to-attachment map and check that the player is isolated.
Do not allocate per-IP history for all350 identities without evidence it is needed.

[Actual-engine experiment and output](decision-evidence/flow-controls.rs),
[output](decision-evidence/flow-controls.txt), [truth reconstruction and hashes](results/2026-11-07-decision-evidence.json).

## 4. Cameras: which extra seconds would add information?

Raw DROPS and LINKS, independently of held endpoint estimates, satisfy:

|Truth run|S6 p2 drop comparisons t versus t+19|S7 incoming-byte comparisons|
|---|---:|---:|
|1|20/20 exact matches|20/20 exact matches|
|2|20/20 exact matches|20/20 exact matches|

This covers all overlapping pairs available in39 recorded seconds. Both series
have nonconstant early phases, not just39 equal values. In truth2, drops start
139,176,141,114, then stay114 through second18 and repeat. The shared-link
19-second structure is already established at one-second resolution. It does
not prove that each camera independently repeats every19 s or establish a
hidden egg; C11/C12 already failed related claims.

The current per-IP [15,25) capture adds source/peer-side comparison around one
important burst. If the question is “does source emission react when delivery
falls?”, keep that useful window and test responsive versus fixed-rate controls.
If the question is “which camera owns the19 s repetition?”, another late window
of20 s is a poor substitute for an early reference.

**Cheaper option:** retain [15,25), and add **[1,6)** for the two reserved cameras
only. Then compare [1,6) with [20,25),19 s later. This includes varying phases,
unlike comparing two flat stretches. It adds200 logical count-code bytes
(2 cameras ×2 observation directions ×50 bins), plus validity/headers and any
unavailable-side representation. That is a payload estimate, not a measured
new wire format. It also requires **early source-IP discovery/control or bounded
retrospective capture**: current camera identities freeze at13 s and cannot
recover [1,6) afterward. This machinery is the main tradeoff, not just log bytes.

Recommendation: defer this early-window change unless per-camera period
attribution is a priority. Existing full-run link drops already answer whether
the shared anomaly repeats. Do not enlarge every general camera slot's history
just to improve these two sources.

## 5. DDoS associations: what the missing pair budget actually costs

Old truth logs contain535/596 pair rows, of which265/307 arrive in the first two
recorded seconds. They lack the new class identity and have omissions, so those
counts are lower bounds, not a complete sizing oracle. In the new late-flood
controls the4 KiB log retains760 pair rows yet none of32 late UDP pairs. Source
maps and destination totals survive independently.

Why those other records cannot prove fan-in:

```text
Same source attachment contains A and B; destinations X and Y each receive100.
World1: A -> X100; B -> Y100.             Fan-in per destination:1.
World2: A -> X50,Y50; B -> X50,Y50.       Fan-in per destination:2.
```

The source maps, total source-port volume and destination marginals are identical.
Without association records both explanations fit. The old truth route evidence
locates Home-user traffic at the Fastly attachment, but cannot recover every
individual source/destination association or separate UDP using the new totals.

**Decision option:** reserve **512 encoded bytes within the existing4 KiB** for
late UDP associations, rather than expanding all discovery state. A32-row batch
with two full-IP literals costs288 row bytes plus its header; it fits512 B even
without dictionary reuse. This is sufficient for that isolated fixture, not a
guarantee under competing late flows. Admission needs bounded fair sampling or
an explicit priority rule, a visible omission count, and a collision/competition
test. It trades some early TCP inventory for late association evidence. If the
question is only destination and burst volume, spend this budget elsewhere.

## 6. Ports, TTLs and release priorities

- Keep the two high-TTL thresholds. Their real-harness boundary test already
  checks arrival65/67 against the simulator's decrement. A full TTL histogram
  lacks demonstrated need and would cost additional counters.
- Keep nonzero-port packet counts. `Packet::new` sets transport ports to None;
  public AppSpec has no source/destination-port configuration and current app
  generation does not assign them. Therefore ordinary TOML replays cannot serve
  as a positive nonzero-port fixture. The existing native injected-packet test
  covers both fields and physical port zero. An end-to-end positive needs a
  dedicated packet-injection fixture, not a claim that zero controls prove it.
  Old truth logging did not preserve these fields, so hidden port usage is unknown.
- Keep explicit missing-side camera/control semantics. A blindly repeated
  table install can reset a counter; transport retries must be idempotent or
  carry state/version handling. Do not mask missing observations with zeros.
- Implement periodic summaries and the38.5 s freeze as approved. TTL/nonzero-port
  counters deserve periodic protection before more optional histories. Validate
  collector drain completion with the added ACK/Sync counters and the exact
  final WASM. These experiments deliberately used the old tested binary and do
  not validate the pending freeze implementation.

## Validation and reproduction

Tested WASM SHA256:
`d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.
No production logger behavior changed. The only Rust edit adds a serialization
probe inside an existing test. Raw traces/WASMs stay ignored under
`runs/local-run3/decision-vault*/`; source, compact audits and the SVG are recorded.

```sh
python3 scripts/run3-decision-replays.py --run all --output runs/local-run3/decision-vault-new \
  --program /tmp/run3-wasm-target/wasm32-unknown-unknown/release/our_logger.wasm \
  --sim /tmp/run3-sim-target/release/competitive_net_sim \
  --dump-tool /tmp/run3-sim-target/release/simlog_dump
python3 scripts/run3-decision-evidence.py --truth-root /path/to/original/Networks-P1
cargo test --manifest-path examples/our_logger/Cargo.toml --features run3 \
  stressed_timer_and_identity_action_batches_have_measured_bounds -- --nocapture
rustc --edition=2024 worlds/run3-validation/decision-evidence/flow-controls.rs -O -o /tmp/flow-controls
/tmp/flow-controls
python3 scripts/plot-run3-decisions.py
```

The extraction script reads completed `decision-vault*` captures and verifies
team-log hashes. Evidence hashes identify the original truth inputs, decoder,
driver, simulator and app/flow code. The diagram distinguishes raw truth-link
measurements, held truth-traffic reconstruction and controlled simulator results.
None is a new hidden truth run or a claim result.
