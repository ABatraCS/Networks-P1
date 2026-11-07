# Controlled run3 validation

These are reproducible public-simulator workload models, **not hidden truth run 3**.
The author wrote the packet oracle from simulator lifecycle semantics and the
accepted design, independently of the logger implementation. Baseline traffic
reuses `worlds/truth-like/run1.toml` and `scripts/truth-suite.py`: inferred run1
population plus run2-shaped sequence, timing, camera and reporting challenges.
The suite does not assert that those inferred plants reproduce hidden eggs.

## Reproduce

```sh
python3 -m unittest discover -s scripts -p 'test_run3_*.py'
python3 scripts/run3-validation.py --output runs/run3-validation
python3 scripts/run3-validation.py --output runs/run3-validation --run all \
  --program examples/our_logger/target/wasm32-unknown-unknown/release/our_logger.wasm
```

Use `--sim`, `--dump-tool`, `--load`, `--timeout` to select frozen build artifacts,
scale traffic or bound subprocesses. Python 3.11+ uses `tomllib`; Python 3.10 needs
`tomli`. Run loads 1.0, 1.25 and 1.5 separately. Heavy trace files can exceed 800 MB
per case; outputs belong under ignored `runs/` or `/tmp`, not in Git. No claims or
submissions occur. Program and simulator/dump-tool bytes are copied to SHA256-named files before any run;
world, program, simulator, dump and team-log hashes are recorded in the audit.
A failed case does not stop the remaining requested cases.

The runner generates sixteen worlds and a manifest with descriptions and hashes:

| Case | Challenge |
|---|---|
| baseline | Unmodified 53-app observed-pattern approximation |
| heavy-mixed | 66 apps, 4,000 packets/s plus echoes, shared sequence across eight source IPs and eight destination IPs, low-nibble collisions, eight small flows, TCP near miss, late camera and final-second discovery |
| pause-qualified | 4.5 s on / 1.5 s off,10 ms initial phase, leaves a genuinely empty sampled second despite boundary packets and control-clock offsets |
| pause-boundary | Same4.5/1.5 pattern at phase 0: a nominal zero second is ambiguous under the observed2ms offset |
| selection-pressure | 13 qualifying UDP slots at S4, exactly16 host interfaces; deterministic12-slot limit |
| identity-pressure | Heavy mix plus 400 distinct endpoint identities from one app's pairs; stresses the 350-IP bound |
| report-pressure | Heavy mix, 4 KB/s export budget and two-report queue |
| delayed-control | Heavy mix with 250 ms control latency versus 100 ms polling |
| wire-loss | Existing camera wire-loss counterfactual |
| healthy-links | Existing camera bottleneck ablation; timing skew remains possible |
| addresses-2 | Seeded full-prefix permutation preserving baseline structure |
| late-stop | Existing Login stream continues into the final second |
| short-pause | 800 ms pause negative control for nine quiet sampled bins |
| ttl-boundaries | Real harness arrival TTL 64/65/66/67/255 threshold controls |
| camera-pinned-competition | Exact S6 p101/p102 cameras against ten busier steady TCP sources |
| camera-pinned-addresses | Same competing-source workload with all IP prefixes permuted |

## Oracle and outcome meanings

`simlog_dump --run3-oracle` emits JSONL from the simulator's existing lifecycle.
It changes neither packet behavior nor the binary trace schema. Ingress provides
full IPs, protocol, kind, TTL and sequence. `PacketEgress` is actual wire start;
`PacketDelivered` is actual host delivery. Neither is inferred from a counter.
Ingress TTL is before the harness decrement; the oracle subtracts one for data
and ACKs and excludes TTL-zero packets that never reach TinyVM. Planted packet
observation copies use the harness's synthetic sequence, not raw absent sequence.

Cumulative records export an exact nanosecond snapshot cutoff (tick plus offset). History records carry per-switch observed minimum/maximum sampling offsets; the audit compares count ranges with the corresponding evidence-derived packet-count envelope and reports ambiguous bins. It never applies an arbitrary numeric tolerance. Camera IP histories count all customer DATA at the selected source IP, including mixed TCP/UDP, and exclude ACKs; TCP is the selection criterion, not an implicit history filter.

The oracle counts repeats by physical local app input, excluding ACKs, internal
reports, keepalives and sequence zero. It retains full-width sequence maxima,
therefore a reset is a below-highest observation. Discovery generations do not
enter this oracle's state. Actual send, receive and delivery have independent
100 ms time bins. Offered-to-host camera/basic observations are explicitly
reconstructed using the configured local destination ownership and ingress;
they are a harness routing proxy, not host receipt. The current static host
attachment model makes that reconstruction possible; transit output offers are
not reconstructed from eventual actual transmissions.

The normalized audit checks original full pair identities and source-IP/app-port mappings, destination tracked
coverage intervals, known+unknown destination conservation, basic traffic,
per-port repeats, cumulative TTL thresholds, nonzero-port zero controls, and
logarithmic history ranges. Invalid bins are unknown. Identical duplicate reports
are idempotent; conflicting duplicates fail. Cumulative TTL reports replace older
totals. Normalized rows are regenerated from the current binary team log, never
loaded from a possibly stale previous artifact.

`audited`, `pending`, and `fail` are separate states. An unimplemented raw-format
adapter or absent modality is **pending**, never a pass. Generator/oracle unit
success alone is not logger correctness. Full decode alone is not full coverage.
Legacy aggregate TRAFFIC checks report their exact byte differences and missing
switch-seconds separately; the run3 replacement needs its basic-counter adapter.

## Coverage matrix

Executable test sources:

- [Independent workload, packet oracle and wire negative tests](../../scripts/test_run3_validation.py): 34 tests, including real installation/deletion ordering, mixed-protocol camera data, exact cutoff offsets, history timing envelopes, conflicting duplicates and malformed records.
- [Real TinyVM discovery and counters](../../examples/our_logger/src/run3_discovery.rs): `full_colliding_bucket_retries_and_mirrors_negative_deltas`, `missing_delayed_generation_and_lost_identity_installs_recover`, `generation_255_256_and_terminal_exhaustion`, `exhausted_pair_inventory_still_installs_and_counts_new_destination_identities`, `last_ip_slot_prioritizes_destination_over_unknown_source_and_conserves_unknown_volume`, plus native sequence/port/TTL/camera boundaries and measured resource limits.
- [History selection, codec and delivery](../../examples/our_logger/src/fine_series.rs): `exact_rules_and_near_misses`, `late_pick_retrospective_live_same_codec_bounded_chunks_and_missing`, `deterministic_selection_limit_and_final_truncation`, `live_and_retrospective_serialization_agree_and_postcutoff_is_ignored`, and source-IP late-install coverage.
- [Combined controller callbacks](../../examples/our_logger/src/run3_controller_tests.rs): actual bounded timer actions, duplicate timestamps, zero versus missing snapshots, malformed full snapshots, late startup, missed final boundary and final-drain backlog.
- [Camera integration](../../examples/our_logger/src/run3_camera_tests.rs): authenticated selection retries, bounded permutation-independent global selection, actual source IP per app port, activation/zero/missing distinctions, and real-pipeline paired remote host offers.
- [Report transport](../../examples/our_logger/src/run3_transport.rs): parent selection on physical port zero, stale/equal/wrong-origin beacons, expiration/flood fallback, bounded output after beacon loss, collector duplicate suppression and control-record exclusion.
- [End-to-end runner and independent byte decoder](../../scripts/run3-validation.py), using the read-only [lifecycle exporter](../../src/bin/simlog_dump.rs).

Status below describes the validation mechanism, not an assertion that the new
logger passes. `Oracle` means executable independent checking exists; `World`
means a simulator workload exists; `Core` requires the combined real-TinyVM tests.
The raw tag 50/tag 51 decoder and normalized adapters are implemented. Final combined-run outcomes are linked below; an executable oracle is not itself a coverage pass.

| Design requirement / strongest negative | Mechanism and evidence | Current boundary |
|---|---|---|
| Full source/destination IPv4 and class, TCP/UDP/ACK, inventory-only identities | `Oracle.pairs`, `audit_normalized(pair)` rejects invented pairs; multi-destination heavy world | Oracle + raw adapter; combined run pending |
| 350 IP / 512 pair bounds and explicit unknown | identity-pressure; destination partition sum rejects omitted small flow | World + Oracle; exact bound-state tests Core |
| Destination totals begin at actual installation; no retroactive credit | destination audit uses `[start_ns,cutoff_ns)`; `test_destination_tracking_has_no_retroactive_credit` | Oracle + actual table7 installation events |
| Known+unknown packets and bytes conserve ingress | `test_known_unknown_destination_partition_cannot_hide_small_flow` | Oracle + raw adapter; combined run pending |
| Basic app/interface send/receive packet and byte counters | `Oracle.basic`, `test_basic_and_camera_offers_are_not_host_deliveries` | Oracle; offered receive labeled |
| Four colliding pairs, duplicate suppression, fullness independent of accounting | heavy-mixed low-nibble skew + small flows | World; precise bucket boundary Core |
| Bucket stale payloads, zero keys, direction/class separation, hits bypass | pair oracle can reject invented identities | Implemented in linked real TinyVM tests |
| Missing/delayed generation, identity reinstall, snapshot gaps, timestamp retries | delayed-control; strict duplicate audit | Delayed world; deterministic missing/duplicate injection Core |
| Mirror wrapping deltas, malformed snapshots | no fabricated identities permitted | Implemented in linked real TinyVM tests |
| Full 16-bit generation, 255→256, 65535 freeze | ordinary 40 s exercises >256 polls | Implemented native `generation_255_256_and_terminal_exhaustion` |
| No discovery punts; forwarding unaffected | trace diagnostics and host delivery retained | Reason-specific punt audit pending/Core |
| Final polling with no subsequent data | late-stop/final-second discovery | World; occupied-bucket-only poll Core |
| Repeat state physical app port across endpoints | heavy shared sequence and `test_app_port_sequence_survives_endpoint_rotation` | Oracle |
| Independent app ports; exclude ACK/keepalive/report/seq0/transit | `test_independent_ports_and_transit_do_not_pollute_repeats` | Oracle; Core checks dataplane |
| Initialize, full-width, reset/wrap, generation must not reset | full-width/reset and planted-sequence oracle tests | Oracle; generation survival Core |
| Exact selection before quantization; steady/stopping UDP negative; pause positive | heavy on/off UDP; baseline Fortnite; 800 packets/bin | World; rule-near-miss selection Core |
| 10 consecutive TCP seconds, mean≥20, stddev<30%; intermittent/late/stopped controls | baseline + heavy late steady/3-on-1-off | World; precise threshold controls Core |
| Log codec zero, bucket boundaries, >255, overflow | `test_count_ranges_zero_above 255_and_overflow`, invalid/raw-u8 rejection | Oracle; same codec network/live/retro Core |
| Late pick history from start; deterministic 12 cap, bounded chunks | late camera + heavy load + report pressure | World; cap/retrospective adapter/Core pending |
| Missing bins not zero, malformed masks/codes | invalid-bin negative test | Oracle; wire mask negative tests implemented |
| Camera two directions, common 15–25 s, own source IP | per-IP emission/host-offer oracle | Oracle + raw adapter; combined run pending |
| Queue offers vs actual wire start vs confirmed receipt | lifecycle transmission/delivery test; healthy/link-loss worlds | Oracle; explicitly distinct |
| Shared link loss cannot prove per-camera loss | wire-loss + direct arrival and delivery bins | World; attribution limited |
| Camera identity selection based on behavior, no hardcoded IP/link | addresses-2 baseline permutation | World; cross-run selection comparison pending |
| No emitted LINKS; retain link counters/drops | decoded kind check rejects LINKS | Executable for legacy; new-format adapter implemented |
| LATENCY preserved; reserve/full log cap | decoded LATENCY and ≤65,535 B checks | Executable; saturation priority stress pending |
| Nonzero SrcPort/DstPort, both count once, absent egress | public worlds supply zero transport ports only | Implemented native `nonzero_transport_counts_once_per_direction_and_missing_egress_never_is_port_zero` |
| Physical port0/host/transit separated and internal exclusions | TTL/sequence oracle negative tests, small-flow traffic | Oracle |
| TTL observed64/65/66/67, 255, strict overlapping thresholds | world starts65/66/67/68; `test_ttl_decrement_strict_thresholds_and_physical_port_zero` | Observed 255 impossible in TOML; implemented native `ttl_thresholds_account_for_harness_decrement_and_exclude_internal_packets` |
| TTL cumulative retry replacement, generation survival, cutoff/zeros | `test_cumulative_cutoffs_replace_not_sum` | Oracle; generation survival Core |
| 8 stages,≤64instructions, one memoryresource/stage,≤4096B input/output | full-width combined program tests | Core; not inferred from small final log |
| Fuel, report congestion and final drain | actual WASM simulator run; out diagnostics; pressure/late worlds | Actual new-program runs pending |

## TTL correction follow-up

The `ttl-boundaries` case adds senders starting at TTL64/65/66/67/255 to the
baseline and audits counters after real harness forwarding/decrement. Current
subtype13 counts arrival TTL >64/>66; legacy subtype3 keeps post-decrement
semantics. The independent decoder/oracle tests both formats. See the follow-up
in [TEST_RUNS.md](../../examples/our_logger/TEST_RUNS.md) for its separate artifact
and result; earlier13-case results below remain historical.

## Current completed execution

The final candidate has completed all 13 cases using the approved nine-quiet-bin
rule: five complete coverage passes and eight incomplete stress/degradation runs.
Every received record checked by the oracle matches numerically. See
[TEST_RUNS.md](../../examples/our_logger/TEST_RUNS.md) and the
[full audit records](results/2026-11-07.json) for hashes and exact missing coverage.
These results supersede the intermediate experiments below. The short-pause
800 ms negative control does not qualify; shifted pauses qualify at 3× load.

## Earlier execution checkpoints

2026-11-07: 34 Python oracle/generator/wire negative tests passed. A **legacy logger
probe**, solely to establish workload acceptance and real traffic intensity,
executed `heavy-mixed` at load 1.0 with program SHA256
`7924843fa85e8e61d8370882b713afe8c305c6f07836bee035011344ed17f882` and world SHA256
`3b8328013fbdcdabf1b6a1d39cc0efc2ce353adc4cbadcc9519c4d12c6586319`.
It produced 617,396 local ingress packets / 169,960,556 bytes, peak 800 packets
per 100 ms, 959 distinct source/destination/classes, 129,169 equal and 7,489 below
sequence observations. The 51,273 B log decoded fully but emitted obsolete LINKS
and lacked second39 for all switches (plus S5's modeled outage). It is **not a
run3 validation pass**. Local evidence: `/tmp/run3-legacy-probe/*.audit.json`.

Combined new-logger replay is in progress; results below must distinguish numerical errors from explicit final coverage gaps. The byte decoder supports tag 50 histories, compact all-missing camera subtype 5, and tag 51 cumulative records including selection status. No hidden truth or server result is
claimed by this suite.

### First combined candidate (superseded)

`heavy-mixed`, load 1.0, program
`a2dcc30491d6ae121761ffaa15e95b09eb4ec8c9b306b7cbe4675e4228126249`
fully decoded at 63,537 B with LATENCY retained and no LINKS. It failed coverage:
useful basic/destination reporting stopped at 20–22 s, every final interface
record was missing, and none of eight selected camera IP histories arrived.
Byte attribution: destinations23,985; pairs8,841; basics8,506; repeats7,482;
status3,541; drops3,530; LATENCY6,219; other records1,433.
The audit also exposed loss of snapshot time offsets. Those timestamp differences
were not silently tolerated: the wire format gained exact cutoff offsets and
measured history timing bounds before rerun.

A subsequent phase 0 `pause-qualified` probe using program
`b4199a88b1eb62319ba5a775760421d7675eb4d49ca9045bba9bcef815a5a118`
had exact basic/destination/repeat comparisons but still exhausted coarse-report
room before final interface totals. Its 200 camera disagreements were traced to
Fastly's mixed UDP 60 pps plus planted TCP 423 pps: the initial oracle counted only
TCP, while the selected-IP DATA counter correctly included both. The oracle now
counts all DATA and has an explicit mixed-protocol/ACK-exclusion regression.
The phase 0 workload is retained as `pause-boundary`; `pause-qualified` now starts
at 10 ms so its positive expectation holds across the measured sampling offset
range. These are documented model/oracle corrections, not hidden-world claims.

### Versions 4 and 5 observations

Program `8e7bac1fba039382d6c12803d29eb9993ad9e4c1cb9a63d3139143264c4c11b1`
had zero numerical disagreements in `heavy-mixed` load 1.0 (60,376B) and
`pause-qualified` load 3.0 (63,579B). The latter checked 300 valid history bins,
including counts above 255, and 1,600 valid camera bins, but 90 history bins and
final interfaces were missing. Both runs remained **pending final coverage**.

Program `79e209768322661081b0607b56933799a84a5b680b676e15395570cf487816c3`
limited exported pair inventory to 4,096 B with explicit logged/omitted totals.
`heavy-mixed` fell to 54,618 B with zero numerical disagreements; S2 still lacked
120 of 221 final destination rows. Its trace reports 19 export-budget drops in
39.15–39.49s, establishing a report-transport failure rather than a counter or
hard-log-cap failure. `identity-pressure` reached the 350-IP bound with zero
numerical disagreements, but also exposed missing final records. Those outcomes
motivated final-snapshot retries and additional inventory-budget reduction; they
are not reported as complete passes.

For each candidate, full local artifacts live under ignored
`runs/local-run3/`. Pair quota omissions are separately reported by tag 51/kind 11;
they do not imply missing mandatory totals. The audit verifies those explicit
inventory byte/row counts against the actual binary log. Missing final totals,
history chunks or either camera observation direction remain coverage gaps even
when all received rows agree numerically.

## Reserved-camera validation

The camera-pinned cases explicitly reorder the inferred baseline's S6 app blocks
to match the recorded run2 attachments: p101 Cam-B and p102 Cam-A. The original
baseline world is unchanged. Both cases require the logged attachment map, both
reserved IPs in the selection, at most six general IPs, and every one of the 100
bins at both source-emission and receiver-side host-offer observations. The oracle
also validates the observed TCP source/attachment and numerical history values.
Deleting a camera selection or even one valid bin fails coverage; duplicate bins
cannot hide missing time. These assertions test camera identity, not just eight
arbitrary valid selections.

Both cases passed with complete required coverage on 2026-11-07; their log sizes
were 50,942 B and 50,999 B. See [the audits](results/2026-11-07-camera-pins.json)
for frozen artifact hashes, numerical checks, and the explicit 100-bin source
and receiver-side observations for each camera. Historical stress gaps remain
listed in [TEST_RUNS.md](../../examples/our_logger/TEST_RUNS.md).

## Collector dictionary validation

The independent decoder supports packed tags 52/53, the shared 512-IP dictionary,
all endpoint modes, raw overflow and strict missing/malformed-reference errors.
Raw switch reports still use full IPs. Native tests cover skipped writes and
transactional dictionary updates; the replay auditor charges pair coverage using
actual encoded bytes rather than re-encoding the expanded records.

The optimized collector completed `camera-pinned-competition` with all required
coverage (771 pairs / 4,086 B), and `heavy-mixed` with 775 pairs / 4,088 B and the
existing S2 final-destination gap. Both have zero numerical mismatches and no
execution failures. [Audit records](results/2026-11-07-dictionary.json) and
[TEST_RUNS.md](../../examples/our_logger/TEST_RUNS.md) include hashes, test counts,
and the first implementation's fuel failure and subsequent correction.

## Late-pair and distributed-dictionary challenges

Three additional controlled worlds exercise collector receipt, not just sender
queue drain or serializer round trips:

- `late-flood`: adds 32 rotating UDP source IPs on S0, one destination on S10,
  2,500 packets/s from 15 s for 14 s, after the original baseline has already
  consumed pair inventory space.
- `late-flood-echo`: the same world with real generator echoes. The independent
  oracle requires equal-sequence observations on that app's ingress port; the
  ordinary numerical audit also checks every received repeat counter.
- `dictionary-distributed`: adds 384 endpoints spread over three source switches
  and three UDP peers at 64 packets/s per source app. It requires more than 512
  distinct exact IPs in the decoded log while checking that no switch observes
  more than 350 distinct host-ingress endpoints. This separates collector
  dictionary overflow from native IP-table exhaustion.

`audit_challenge` independently compares late flood pair identities with the
packet oracle, checks that all 32 sources actually sent traffic after 15 s, and
rejects absent echo fixtures. Missing late pairs produce `pending` / nonzero exit
status even if all normal counters are correct. Complete late inventory is a
stress objective beyond the current bounded pair quota, not an existing delivery
guarantee. The reports retain each missing identity instead of inferring it from
an omission count. The final destination coverage audit counts distinct IPs at
the final cutoff: duplicate rows or an older snapshot cannot fill a missing row.

Run with:

```sh
make run3-validation RUN3_CASES="late-flood late-flood-echo dictionary-distributed"
```

See [TEST_RUNS.md](../../examples/our_logger/TEST_RUNS.md) for actual outcomes and
[the audits](results/2026-11-07-expanded-challenges.json) for exact artifact hashes.
