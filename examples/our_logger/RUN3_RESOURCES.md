# Run 3 native resource measurements

**ID-only format update:** the current source uses 2,048 output IDs, explicit
atomic definitions, fixed three-byte pair rows and two-byte other IP fields.
There are no endpoint modes or literal fallbacks in new records. Existing
350-IP native counters and full-IP network reports are unchanged. The 4ebd035
replay tables below describe the prior format; see the latest TEST_RUNS entry
for the new artifact's measurements. The ID-only artifact `860629636989914bcfe996a3e81602f62529c272ce776be83f40785ad4a0d3bd`
passes seven replays (including 2× heavy/camera traffic), with 40,457–63,543 B
logs and no observation-limit/log refusal diagnostics. First-use definitions
reduce baseline pair inventory to 506 rows versus 683 under the unchanged quota;
this is a measured tradeoff, not a silent increase in the allowance.

Measured on 2026-11-07 in the isolated run-3 implementation, with the actual
TinyVM interpreter and SDK postcard serializer. `run3` is a separate profile;
the previous customer/route/sample profile remains available without that feature.
The standalone run-3 allocation follows the user's approved replacement of the
expensive old telemetry while retaining basic app traffic and LATENCY.

## Native pipeline

Eight stages contain **64, 61, 62, 64, 59, 64, 63, 64 instructions**. The actual
TinyVM validator accepts every stage's forward branches, declared ALU/memory
budgets, and one memory resource per stage. Stages 1, 4, 6 and 8 are full. Nine combined paced replays pass; Delayed-control testing is complete with explicit degraded coverage.

There are two exact tables: table 7 has capacity 1,024 for up to 350 IP identities,
512 directed pair/class identities and the reserved generation entry; table 8
has eight selected camera source-IP entries. Register array 7 has 145 cells:
one generation watermark, eight padded 16-cell buckets, and 16 independent
full-width app-port sequence maxima. Camera entries do not select by hardcoded IP.
The S6 p101/p102 reservations consume two existing slots, leaving six general
slots; early binding and the extra reference reuse those native counters. A two-resolved-IP
reservation control adds 14 payload bytes plus the variable-size report header
(21 B total when the sample offset is zero); initial binding is sent during ticks 1–5. The collector freezes the immutable
reserved prefix at 0.5 s, rebroadcasts through 1 s, and appends general slots at
13 s. Missing early identities stay unresolved. The [1,6) reference requires
actual pre-1 s installs; tests exercise both source emission and remote offers.

Counter array 7 contains **1,050 cells**:

| Cells (inclusive) | Meaning | Stressed serialized values |
|---|---|---:|
| 0–72 | Watermark and eight compact generation buckets | 379 B |
| 73 | Failed bucket insertion attempts | 3 B |
| 74–75 | Inventory-only/untracked pair packets and bytes | 7 B |
| 76–775 | Every learned IP's destination packets and bytes | 2,450 B |
| 776–777 | Unknown destination packets and bytes | 7 B |
| 778–841 | 16 app ports × sent packets/bytes, offered received packets/bytes | 224 B |
| 842–873 | App-port TCP/UDP data packets | 96 B |
| 874–905 | App-port equal-to-highest/below-highest observations | 96 B |
| 906–985 | 20 interfaces × nonzero-port ingress/egress, arrival TTL >64/>66 | 240 B |
| 986–1001 | Eight camera source IPs × emission/host-egress-offer data packets | 48 B |
| 1002–1033 | 16 app ports × ingress/host-offer ACK packets | 96 B |
| 1034–1049 | S1 p101/p102 × two directions × TCP/UDP/ACK/other packets | 48 B |
| | Counter values subtotal | **3,694 B** |
| | Twenty full port-drop rows | 280 B |
| | Event/array/time overhead | 11 B |
| | **Timer input total** | **3,985 / 4,096 B** |

The envelope uses maximum 16-bit generations, full-width IPv4 pair keys, all
350 destination rows populated, packet counters `(1<<21)-1`, byte counters
`(1<<28)-1`, and 20 ports dropping in both queues. It is a stated traffic-counter
envelope, not a bound for arbitrary u64 growth. Register padding is not serialized.

Eight four-way buckets retain up to 32 pending records, bounded per bucket.
Sixteen buckets would require **4,361 B** and fail the combined input limit.
Supported independent configurations measure 3,656 B (one bucket), 3,703 B (two),
3,797 B (four), and 3,985 B (eight). The WASM profile fixes eight buckets and
16 app slots. It refuses interfaces outside switch ports 0–3 and app ports
100–115 rather than aliasing them; physical port zero is valid.

The compact discovery class word additionally stores the observed attachment:
`((physical_app_port - 99) << 2) | class`. The learner exports the class separately
and retains source-IP to physical-port associations for behavior-based selection.
Pair identity remains `(source IPv4, destination IPv4, class)`. A repeated triple
seen at another app attachment can occupy another pending record, but retains
one learned identity. There are **zero dedicated pair-volume counters**: all
eligible traffic remains in the explicitly untracked pair-volume total while
learned destination totals provide an independent overlapping view. The 512-pair
inventory limit does not block IP learning or repair. If just one IP identity
slot remains and both endpoints are new, the destination takes that slot; the
pair waits for both endpoint identities. Capacity rejections remain explicit.

## Controller and output

The precompiled program is byte-identical to native assembly. WASM init loads it
instead of parsing assembly under fuel limits. The complete setup is **1,834 B**.
A measured full eight-bucket identity-install batch is 1,588 B. Independent actual
`OurLogger::on_timer` tests combine discovery, camera control, report queues,
local writes and LATENCY. The current mixed-controller fixtures measure maxima
of **2,379 B** at the collector, **3,937 B** at S3 and **3,350 B** at S6. These
are fixture maxima, not a proof for arbitrary reports. The focused combined
summary/controller suite passes 56 tests. The final paced actual-WASM artifact passes nine combined cases. The first
monolithic-freeze replay exhausted fuel; that failure is retained below as history.

The collector now freezes its cache in **O(1) at tick 385**. Each callback moves
at most **128 identities** into records of at most 32 same-cutoff rows, then logs
at most **2,400 encoded bytes**, checking the combined action budget. Ordinary
records/history preserve **16 KiB**; summary writes leave **2 KiB** for final
metadata. Cache preparation and failed writes do not advance delivery counts.
SummaryEnd reports identities, including unprepared ones, not record counts.
A 700-destination native pressure case drains completely; 5,250 identities
retain explicit pending coverage at the deadline. The final paced artifact also
passes actual-WASM fuel checks in all nine normal/pressure cases; the native
pressure test still demonstrates that arbitrary maxima need not drain fully.

History payload bounds before network envelopes are: **320 B** for a 200-bin
Fortnite sample in ten full chunks; **126 B** for one reserved-IP [1,6) reference
record containing both 50-bin observation channels; **3,440 B** for all sixteen
Sync histories with packed 20-bin chunks, or **1,840 B** if every chunk is a
constant RLE run. Partial/live chunk headers can alter the Fortnite total.

Reports flood over switch ports, excluding the ingress port. Locally produced
reports drain at most one bundle per timer callback, spreading the regular
two-second accumulation over multiple callbacks. Unsent records remain queued
when the serialized action limit prevents transmission. Actual controller tests
check four-port batches stay below 4,096 B and retain unsent backlog under load.
When keepalives identify a direct collector neighbour, that port's copy is
injected first, before all alternate copies. This gives the direct copy priority
when the export token bucket can fund only part of a flood. A regression uses
the simulator's actual export bucket with only one copy's tokens remaining.
A directional-starvation regression delivers a report over an alternate path
while its shortest-path copy is held beyond the simulation deadline. A tree
selected by reverse beacon timing was rejected: actual replay showed that a
fast incoming beacon can select a reverse low-priority queue delayed by more
than four seconds behind customer traffic.
The transport is best effort: it has no delivery acknowledgments, and neither
an empty sender queue nor a history production End record proves collector
receipt. Packets already sent and lost are not repaired by a later beacon.

The new `run3_export.rs` scheduler addresses measured local export-budget loss.
It reads the public `InitInput.observe` rate/burst, maintains the matching exact
byte token bucket and enqueues every InjectPacket copy FIFO. Each copy spends
40 header bytes plus its payload. Direct-neighbour and alternate-path copies
are retained in their action order; lack of tokens delays a copy instead of
silently dropping it. Non-injection actions remain immediate. Scheduling runs
on every punt callback and 100 ms timer and also respects the **4,096 B callback
serialization limit**. No TinyVM cells or stages are added, so the 1,050-cell /
3,985-byte native envelope is unchanged; controller fuel still requires replay.

FIFO capacity is **4,096 packet entries and 1 MiB accounted entry/payload memory**.
Local admission rejections set Status mask **8 (bit 3)** and contribute to the
existing tenth Status field alongside skipped log records. That sum represents
two kinds of skip events, not unique reports or data-plane packet loss. The
scheduler cannot turn finite buffers or a 40 s deadline into guaranteed delivery.

The preceding corrected **unpaced** actual-WASM replays passed baseline/heavy at
2× and both 32-source late-flood controls. Selection pressure passed at **63,540 B**.
Identity pressure recorded **65 export-budget drops**, missing Sync's 22–24 s
span and leaving **30 destination rows at their 16 s cutoff**. Those measurements
remain the failure footprint motivating pacing. The final paced artifact
`4ebd03539b0010c4b86515003502926c8c995cfa4b62232337d567a1cd21d605`
passes nine actual-WASM cases, including identity pressure at 49,415 B with no
export diagnostics or missing coverage. The full matrix and
[compact audit manifest](../../worlds/run3-validation/results/2026-11-07-implemented.json)
are linked from [TEST_RUNS.md](TEST_RUNS.md). Final paced selection pressure uses
63,542 / 65,535 B. Monolithic-freeze fuel failure, Sync-class mapping failure and
unpaced export loss are preserved as corrected predecessors, not passes.
Delayed-control testing is complete with explicit degraded coverage; fixed 350 native IPs per switch and
the explicit incomplete 5,250-identity drain remain limits.

Additional same-artifact checks pass camera address permutation (**43,943 B**)
and distributed dictionary pressure (**44,653 B**, **737 exact logged IPs**,
per-switch observed maximum **273**). The dictionary's literal fallback is
exercised; native capacity remains 350 IPs per switch.

The **250 ms delayed-control negative test was performed**: exit 0, full decode,
no diagnostic/numerical errors and **19,156 B**. It intentionally fails coverage,
with actual freeze tick 387 and SummaryEnd at 399 reporting **1,002 identities,
640 written, 362 pending**. There are 715 stale-destination coverage entries,
56 missing interfaces, eight missing status switches, sixteen invalid Sync
channels under stale sampling and no LATENCY. This is explicit degradation under
control delays longer than 100 ms; it is not counted among the nine complete
cases. No repeated camera-install workaround or new sampling design is claimed.
The **4,000 B/s export, 2,000 B burst, two-packet queue** negative test is also
complete and **incomplete in coverage**. Its **38,602-byte** log fully decodes,
with simulator exit 0 and no diagnostic, numerical or integrity errors.
SummaryEnd reports **998 total identities, 998 written, zero pending**, with
freeze tick **385** and drain tick **392**. Nevertheless, the audit finds
41 stale basic rows, 94 stale interface rows, 38 stale destination rows,
108 stale ACK rows, missing HistoryEnd records for all 14 switches, and three
camera observation sides without valid bins. An empty collector cache proves
that received summaries were drained; it does not prove complete report receipt.
This is a documented lower-bandwidth limit, not a release pass.

The final matrix is complete: **11 cases executed, nine complete passes and two
negative cases with explicit incomplete coverage**. No validation run remains
pending; stronger recovery under these degraded conditions is outside the
implemented scope.

The tests also force twelve histories to qualify in the last measured second:
retrospective delivery starts, and the final record explicitly marks its remaining
backlog truncated. Missing snapshots remain missing; covered zeros remain zeros.
The normal final measurement cutoff is 39 seconds, with transport drain afterward.
If that callback is missed, the first valid snapshot through 39.5 seconds is
exported with its actual later timestamp; it is never relabeled as 39.0 seconds.
A regression checks a 38.9-to-39.1-second callback gap and a skipped 39.7-second
finish callback. Entirely missing final observations remain missing coverage.

Discovery controls retry on an identical callback timestamp; newer callbacks
within one 100 ms bin can learn without duplicating measurement reports. Older
callbacks do nothing. Camera installs are deliberately issued once per immutable
selection, separately from cached discovery retries. A lost camera install is
not repaired by selection rebroadcast: that side remains explicitly missing
until a positive counter establishes observation. Retrying install-only entries
would append duplicates to this simulator's exact table.

Camera/Fortnite histories and sequence observations use data packets only.
Basic app/destination observations retain their existing eligible packet kinds.
General ACK counters count kind=ACK in both attachment directions, including
zero-size ACKs. Sync counters split TCP data, UDP data, ACK and other exclusively,
with ACK-kind precedence, and exclude zero-byte announcements. Logger reports and keepalives are excluded before counting.
Camera receive means a queue offer to a destination host, never confirmed receipt.
All per-packet flags that could survive another switch hop are reset before use.

Reproduce the native checks:

```sh
cargo test --manifest-path examples/our_logger/Cargo.toml --features run3 --lib run3_ -- --nocapture
```

## TTL threshold correction

The current build compares VM-visible TTL >=64 and >=66, equivalent to arrival
TTL >64 and >66 before the harness decrements it. The two threshold constants
changed; stages, counter slots, instruction count and wire row sizes did not.
Subtype13 distinguishes these records from legacy subtype3 post-decrement counts.

## Collector-only dictionary follow-up

The log dictionary holds 2,048 exact IPs shared across all reporting switches.
It compresses IP-bearing run3 totals, inventory and camera histories at log write
time, while network reports and native counters remain unchanged. The per-switch
350-IP counter allocation is unchanged; the combined ACK/Sync profile now uses
3,985 bytes at the stressed timer envelope.
Pair rows are fixed at three bytes; other IP fields use two-byte IDs.
Each newly defined IP adds six bytes plus three bytes per definition frame.
There is no literal fallback; exhaustion is explicit. Both camera windows use
IDs in the log. Historical 512-ID replay figures above describe their named
artifact, not the new format.
The pair log quota is 4,096 actual encoded bytes, including definitions. There is no additional
TinyVM table, memory resource, instruction stage or 100 ms sampling cost.

Dictionary preview uses the committed map by reference plus a small per-record
set of proposed IDs. It must not clone the whole dictionary for every attempted
write: the first replay exposed collector fuel failures with that approach.
Real-WASM replay, rather than native serializer tests alone, validates this cost.
The complete byte format is in [RUN3_DICTIONARY.md](RUN3_DICTIONARY.md).
