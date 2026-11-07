# Run 3 native resource measurements

Measured on 2026-11-07 in the isolated run-3 implementation, with the actual
TinyVM interpreter and SDK postcard serializer. `run3` is a separate profile;
the previous customer/route/sample profile remains available without that feature.
The standalone run-3 allocation follows the user's approved replacement of the
expensive old telemetry while retaining basic app traffic and LATENCY.

## Native pipeline

Eight stages contain **53, 62, 61, 47, 59, 55, 55, 64 instructions**. The actual
TinyVM validator accepts every stage's forward branches, declared ALU/memory
budgets, and one memory resource per stage. The final stage is full.

There are two exact tables: table 7 has capacity 1,024 for up to 350 IP identities,
512 directed pair/class identities and the reserved generation entry; table 8
has eight selected camera source-IP entries. Register array 7 has 145 cells:
one generation watermark, eight padded 16-cell buckets, and 16 independent
full-width app-port sequence maxima. Camera entries do not select by hardcoded IP.
The S6 p101/p102 reservations consume two existing slots, leaving six general
slots; they add no TinyVM stages, instructions or counter cells. A two-resolved-IP
reservation control adds 14 payload bytes plus the variable-size report header
(21 B total when the sample offset is zero); it is sent at seconds 10, 11 and 12.
The collector logs one final resolved/missing map at selection.

Counter array 7 contains 1,002 cells:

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
| | Counter values subtotal | **3,550 B** |
| | Twenty full port-drop rows | 280 B |
| | Event/array/time overhead | 11 B |
| | **Timer input total** | **3,841 / 4,096 B** |

The envelope uses maximum 16-bit generations, full-width IPv4 pair keys, all
350 destination rows populated, packet counters `(1<<21)-1`, byte counters
`(1<<28)-1`, and 20 ports dropping in both queues. It is a stated traffic-counter
envelope, not a bound for arbitrary u64 growth. Register padding is not serialized.

Eight four-way buckets retain up to 32 pending records, bounded per bucket.
Sixteen buckets would require **4,217 B** and fail the combined input limit.
Supported independent configurations measure 3,512 B (one bucket), 3,559 B (two),
3,653 B (four), and 3,841 B (eight). The WASM profile fixes eight buckets and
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
instead of parsing assembly under fuel limits. The complete setup is **1,669 B**.
A measured full eight-bucket identity-install batch is 1,588 B. Independent actual
`OurLogger::on_timer` tests combine full discovery, camera control, normal report
queues, local writes and final LATENCY across 400 callbacks. Their largest output
is **3,978 B** at the collector and **3,937 B** at a reporting switch with four
switch ports using paced flooding. The reservation follow-up also exercises S6
candidate controls under the same mixed load (3,334 B maximum), and the collector
now selects both reserved sources plus six general sources in that fixture.
These are tested cases, not a proof over arbitrary report/input contents. Actual
WASM fuel and world replay results are recorded separately by the integration
validation; native assembly success alone does not establish fuel health.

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

Camera and source-protocol histories and sequence observations use data packets
only; basic app and destination observations include ACKs and other eligible
packet kinds. Logger reports and keepalives are excluded before counting.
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

The log dictionary holds 512 exact IPs shared across all reporting switches.
It compresses IP-bearing run3 totals, inventory and camera histories at log write
time, while network reports and native counters remain unchanged. The per-switch
350-IP counter allocation and 3,841-byte stressed timer input remain unchanged.
The pair log quota is now 4,096 actual encoded bytes. There is no additional
TinyVM table, memory resource, instruction stage or 100 ms sampling cost.

Dictionary preview uses the committed map by reference plus a small per-record
set of proposed IDs. It must not clone the whole dictionary for every attempted
write: the first replay exposed collector fuel failures with that approach.
Real-WASM replay, rather than native serializer tests alone, validates this cost.
The complete byte format is in [RUN3_DICTIONARY.md](RUN3_DICTIONARY.md).
