# How our logging system works

A field guide to the current `our_logger` implementation: what it measures, exactly how the binary format works, how observations cross the network, and how a truth logger becomes a small egg-claim logger.

**Scope:** checked against the source in this checkout on November 3, 2026. Examples marked “worked example” are illustrative, not measurements from a hidden run. Build features change both what is measured and what is exported. An older submitted `.wasm` or `team.log` may use an older format.

## 1. The entire system in one picture

```mermaid
flowchart TD
    P[Packets traverse a switch] --> D[TinyVM data plane: counters and registers]
    P --> K[Selected packet copies: keepalives, reports, new pairs, host samples]
    D --> T[Controller timer: difference counters and summarize windows]
    K --> C[Controller on_punt: learn identities, delays, pairs]
    C --> T
    T --> F[Build-specific filters: switches, modalities, ports, thresholds]
    F --> R[Typed records encoded as compact bytes]
    R --> L{Is this the logger?}
    L -->|Yes| W[Local logging path]
    L -->|No| B[Bundle records with origin and sequence number]
    B --> N[Flood reports across switch links]
    N --> U[Each receiving controller deduplicates]
    U -->|Not logger| N
    U -->|Logger| W
    W --> A[Write records individually; hold LATENCY until late]
    A --> FILE[team.log: concatenated record bytes]
    FILE --> DE[Decode tags and fields]
    DE --> RE[Reconstruct held cells and resolve host ports]
    RE --> V[Print tables or build detector views]
    V --> ANS[Detector returns one boolean]
```

The harness forwards customer packets. Our switch program observes them; it does not choose the customer forwarding behavior in A3. A data-plane counter can see every eligible packet without paying for a controller event per packet. A **punt** sends a copy to the controller, subject to the event budget. These are different observation mechanisms.

A **record** is one typed measurement. A **report** is a network packet carrying one or more records. The **team log** is the surviving records concatenated at one designated switch. Those three layers have different headers and different failure modes.

## 2. Three files that must not be confused

| File | Contents | Consumer |
|---|---|---|
| `team.log` / a `--team-log` output | Exactly the bytes accepted from the logging switch's `log_write` actions | `our_logger` decoder, print tool, claim detector |
| `customers.txt` | External mapping from address ranges to customer names | Human analysis and the print tool's optional `--names` input |
| `.simlog` / a `--log` output | Full structured simulator events, including information unavailable to the hidden-run detector | `simlog_dump` and browser viewer |

`team.log` is binary despite its filename. It is not JSON, CSV, newline-delimited text, or a `.simlog`. There is no automatic filename-dependent conversion.

The simulator event log has its own `[length u32 LE][postcard LogFrame]` framing. **That framing does not appear in `team.log`.** The team stream has no file magic, version field, checksum, universal record length, separators, or end marker. Its one-byte record tags define the layouts.

The detector receives only `team.log` bytes. It does not receive `customers.txt`, the world configuration, a full event trace, or the current network state. Customer names are analysis aids; on-wire customer identities are address ranges and numeric indices.

## 3. Where the measurements come from

### 3.1 Traffic volume: packet and byte counters

The data plane classifies traffic into four base classes:

| Base class | Meaning |
|---:|---|
| 0 | Other protocol |
| 1 | TCP (`ip_proto == 6`) |
| 2 | UDP (`ip_proto == 17`) |
| 3 | ACK (packet kind 4; handled separately from protocol) |

Ingress traffic is counted at host-facing ports, numbered 100 and above. Transit packets are not counted again as new traffic entering the network. Packet counts and byte counts are separate cumulative counters. At second boundaries the controller subtracts the previous snapshots to obtain interval totals.

The controller runs on approximately 100 ms boundaries, but traffic records summarize seconds. `sec = 12` means the interval beginning at 12 seconds and ending at 13 seconds, sampled by the boundary timer. It does **not** mean the record arrived at the logger at 12 seconds. Scheduling/control delays can make boundaries slightly late.

There are two identity modes:

- **Ordinary claim mode:** a longest-prefix-match customer table maps a packet's source address to customer index `k + 1`; index 0 is unmatched. ACKs use the destination address so they are attributed to the customer being acknowledged. At most 15 selected customer ranges are counted separately.
- **Truth mode (`routes`, which enables `BY_PORT`):** counters use the local host port instead. `PORT_TRAFFIC` stores that port in the field named `cust`. `HOSTS` tells the offline reader what address belongs to the port. This avoids growing every switch's counter arrays with the global contract size.

Truth mode has 16 individually tracked host-port positions and a shared overflow block logged as port 255. It is not unlimited host granularity. Its route tracking separately has room for 40 customers; the customer list itself can include more. Byte-sized identities ultimately limit what the decoder can represent.

### 3.2 Class flags: direction and sequence-zero traffic

The class byte carries both a base class and flags:

```text
bit 7 (0x80): ingress packet had seq == 0
bit 6 (0x40): egress to a host, rather than ingress from a host
bits 0–5:    base class; 4 is the special new-pair count
```

Examples: `0x01` is ordinary TCP ingress; `0x81` is TCP ingress with sequence zero; `0x42` is UDP egress to a host.

**Sequence-zero ingress is a separate bucket, not an extra duplicate count.** Sum the flagged and unflagged ingress buckets to get total ingress traffic. Do not mistake “unnumbered” in old labels for a reliable marker of planted packets: the implementation tests `seq == 0`, which normal streams also have.

Egress cells are enabled by `routes`. They describe packets counted as leaving toward a host. They are not an additional source of offered traffic: adding ingress and egress would double-count the two observations of a delivery path.

In per-port truth mode, an ACK belongs to the host port where it was observed, often the receiver's port. Offline resolution does not magically turn this into claim-mode ACK attribution. A truth build and a claim build can therefore assign the same ACK to different customer rows.

### 3.3 New address pairs: approximate novelty, plus sampled identities

A 4096-slot register tracks whether a hash bucket has ever been used:

```text
slot = (src + (dst XOR 0xA5A)) AND 0xFFF
```

For a non-ACK packet entering from a host, the first use of a bucket increments a new-pair counter and, in builds that enable it, punts the packet so the controller can store `(src, dst)` in a `PAIRS` record.

This is **not TCP connection tracking**: there is no five-tuple, handshake state, timeout, or connection reset. It is source/destination novelty over the run. The register stores occupancy, so collisions suppress genuinely different pairs. The class-4 count is exact for observed first-use hash buckets, not exact unique connections. `PAIRS` can miss further information because its punts are budgeted even when the data-plane count succeeds.

A scanner may stand out by many new destinations. One sequence-zero packet alone does not establish a scan. Class-4 cells have `pkts = new bucket count`, `bytes = 0`; exclude them from packet-volume totals.

### 3.4 Host identity: sampled address learning

Truth mode learns a host port from a packet sample, initially and then every 65,536 packets. `HOSTS` lists `(port, address)` pairs. The first observed identity wins during offline resolution. The controller exports identities after new learning and periodically every 10 seconds.

This keeps host naming cheaper than punting every packet. It also means missing samples or reports can leave a port unnamed. The resolver creates a synthetic identity for that case rather than quietly assigning all traffic to customer 0.

### 3.5 Link latency: keepalive samples

The harness sends 64-byte keepalives on switch-to-switch links. A received keepalive includes its sender, sender port, sequence number and send time. The receiver learns its local port's neighbor and computes:

```text
one-way delay toward this switch = arrived_ns − sent_ns
```

Using `arrived_ns` avoids adding time waiting for the controller to process the punt. Controller budget exhaustion can still lose samples or change which reporting window receives a delayed sample.

Each window records count, p1, median, and p99. Percentiles use nearest rank: `ceil(q × count / 100)`, with a minimum rank of one. Empty samples produce zeros; **count zero means no observed samples, not proof of zero delay**.

For a row at S2 naming neighbor S1, the measured direction is **S1 → S2**. Comparing both ends distinguishes directional asymmetry. The samples include link queuing effects, so high delay alone does not separate injected delay from congestion.

### 3.6 Link silence and recovery: state transitions

A port becomes silent after no processed keepalive observation for ten keepalive periods. The code only watches ports whose neighbor has already been learned. A link that never produced any observation is not automatically represented by a `SILENT` record.

`SILENT.at_ms` stores the **last heard arrival time**, not the later instant at which the timeout was detected. `HEARD.at_ms` stores the controller timer's current time when recovery is recognized. Neither is an exact hidden link-failure timestamp.

Keepalives compete with customer traffic on their link and share punt-processing resources with reports and samples. Congestion or a busy observer can therefore resemble link silence. Both-end observations and drop evidence are stronger than an isolated one-end silence.

### 3.7 Capacity, drops, link bytes, routes and TTL

| Modality | What it actually observes | Important interpretation |
|---|---|---|
| `CAPACITY` | Initial supplied port capacity, converted from bit/s to kbit/s | Emitted once around the third timer, ~0.2 s. Not a continuous measurement of later capacity changes. |
| `DROPS` | Per-port refused packets accumulated across timers | Queue 1 is counted as reports; the remaining dropped count is labeled customer. Counts packets, not bytes or per-customer identities. |
| `LINKS` | Bytes arriving on switch-facing ports during each second | Excludes protocol-93 reports; includes keepalives. At S2 facing S1 it measures S1 → S2. |
| `ROUTES` | Set of egress ports actually used by each customer/direction | Observation of use, not a complete configured forwarding table. Quiet customers retain their last observed route. |
| `MINTTL` | Lowest observed TTL in each ingress-port class during a window | Switch ports 0–3 have separate classes; all host ports share class/port 100. TTL is capped at 64. |

`ROUTES` is exported on change and refreshed every 10 seconds. Route direction 0 means data toward the peer; direction 1 means ACKs toward the customer. A route with several ports records a set, not the traffic split proportions. The print tool's equal-split reconstruction is an analytical assumption.

**Current TTL window size is one second** (`TTL_WINDOW_S = 1`). Some existing comments still say five seconds. A `MINTTL.end_s = 13` row describes the window ending at 13 seconds, whereas traffic `sec = 12` labels the start of its corresponding second.

## 4. How records travel from a switch to the logger

### Step 1: select the logger

The chosen switch calls `name_logging_switch()` on its time-zero timer. The simulator keeps the first successful claimant for the run. Only that switch's writes are accepted. Our program chooses one explicit ID; it does not run a dynamic leader election or fail over to a replacement.

The usual hidden-grid truth logger is S7. Specific claim builds choose other locations. On the next timer the logger writes `CUSTOMERS` when that build needs the customer list.

### Step 2: summarize locally and apply the build filter

Each switch's timer gathers its records. Feature-specific filtering keeps only relevant source switches, record kinds, ports or TTL values. Filtering happens before report creation. A switch excluded as an observation source can still relay other switches' reports.

Not all filtering eliminates local work: some counters and controller operations remain even when their resulting records are discarded. Features also remove some data-plane instrumentation or punts. “Sends nothing” and “does no work” are different claims.

### Step 3: bundle whole records

If the producer is the logger, its records go directly to the local logging path without network transport.

Otherwise, `originate` packs consecutive whole encoded records into bundles with a target of **805 record bytes** (`5 + 8 × 100`). It does not split a record across reports. Traffic and pair vectors are chunked at 100 entries, keeping their ordinary record sizes within that target.

```text
Report payload, little-endian:
┌──────────────────┬──────────────────┬──────────────────────────────┐
│ origin switch u32│ report seq u32   │ encoded record A, B, C, ...  │
│ 4 bytes          │ 4 bytes          │ up to 805 B by bundle target │
└──────────────────┴──────────────────┴──────────────────────────────┘
```

The 8-byte envelope is transport metadata. It is **not** written into the final log. Each record already identifies its measurement source where needed. Bundling several modalities reduces controller events and repeated report headers.

### Step 4: flood over switch links

The producer injects a copy on every switch-facing port. The report uses IP protocol **93**, source and destination **224.0.0.7**, and an injected TTL of **1**. These addresses identify the report convention; this is not ordinary shortest-path unicast routing to S7.

A receiving switch punts the report to its controller. If the report's `(origin, sequence)` has already been seen, it discards that copy. Otherwise it marks the report seen and:

- at the logger, decodes its records and passes each into the logging path;
- elsewhere, injects copies on every switch-facing port except the arrival port.

Each relay creates new injected packets. Thus TTL 1 does not limit the overall report to one hop: the controller-mediated forwarding re-injects each hop. The deduplication set prevents reports circulating forever around cycles. The origin marks its own report seen before flooding, preventing a returning copy from restarting it.

### Step 5: accept partial delivery as a possibility

This is best-effort flooding, with no general acknowledgement/retransmission protocol. Reports spend export tokens and traverse a small lower-priority report queue. The documented default queue holds four report packets. A packet too large for the harness's customer-packet limit is refused. Punts have a per-switch rate/backlog budget; the project discusses runs with an 80-events/s budget, but the harness configuration supplies the actual budget.

Duplicates still cost arrival/processing resources before controller deduplication. More network paths improve opportunities to reach the logger but can also increase duplicate load. A relay that accepted a report but failed to export it does not retry simply because another copy arrives: it has already marked it seen.

### Step 6: write records separately

The logger writes each decoded record separately, even if it arrived in a multi-record bundle. If a large record does not fit, a later smaller record may still fit. Losing a whole bundle merely because its total size exceeds the remaining cap would waste those smaller records; individual writes avoid that.

The file order is **logging order**, not guaranteed observation-time order. Reports take different paths, and latency records are deliberately deferred. Sort or group by the appropriate embedded timestamps for analysis. Preserve per-switch update semantics when reconstructing compressed traffic; the current held-cell reader processes records in their input order rather than repairing arbitrary out-of-order streams.

## 5. The binary record format, byte for byte

All multi-byte integers below are **unsigned little-endian**. `u8`, `u16`, `u24`, and `u32` occupy 1, 2, 3, and 4 bytes. `n` is the count of rows, not a byte length. The next record begins immediately after the calculated end of the current record.

| Tag decimal (hex) | Record | Header after tag | Each repeated row | Total bytes |
|---|---|---|---|---:|
| 1 (`01`) / 2 (`02`) | SILENT / HEARD | switch:u8, neighbor:u8, port:u16, at_ms:u32 | None | 9 |
| 3 (`03`) | CUSTOMERS | n:u8 | prefix:u32, prefix_length:u8 | 2 + 5n |
| 13 (`0d`) | TRAFFIC | switch:u8, sec:u16, n:u8 | cust:u8, class:u8, pkts:u16, bytes:u24 | 5 + 7n |
| 16 (`10`) | PORT_TRAFFIC | switch:u8, sec:u16, n:u8 | host_port:u8, class:u8, pkts:u16, bytes:u24 | 5 + 7n |
| 17 (`11`) | HOSTS | switch:u8, n:u8 | port:u8, address:u32 | 3 + 5n |
| 6 (`06`) | PAIRS | switch:u8, sec:u16, n:u8 | source:u32, destination:u32 | 5 + 8n |
| 12 (`0c`) | LATENCY | switch:u8, end_s:u16, n:u8 | port:u8, neighbor:u8, count:u8, p1:u16, p50:u16, p99:u16 | 5 + 9n |
| 7 (`07`) | CAPACITY | switch:u8, n:u8 | port:u16, kbps:u32 | 3 + 6n |
| 8 (`08`) | DROPS | switch:u8, sec:u16, n:u8 | port:u16, customer_drops:u32, report_drops:u32 | 5 + 10n |
| 14 (`0e`) | LINKS | switch:u8, sec:u16, n:u8 | port:u8, bytes:u24 | 5 + 4n |
| 10 (`0a`) | ROUTES | switch:u8, sec:u16, n:u8 | cust:u8, dir:u8, ports_bitmap:u8 | 5 + 3n |
| 15 (`0f`) | MINTTL | switch:u8, end_s:u16, n:u8 | port:u8, ttl:u8 | 5 + 2n |

The decoder also accepts older tags: **4** uses a u32 traffic byte count (8-byte cells), **5** uses a 17-byte latency row with u16 port/count and u32 delays in microseconds, **9** uses a u16 port/u32 bytes link row (6 bytes), and **11** uses u16 port/u8 TTL (3 bytes). The current encoder emits the compact versions. Old and new tags normalize into the same Rust record variants where appropriate.

### Worked example: one traffic cell

```text
0d 02 0c 00 01 03 02 2c 01 e0 93 04
```

| Offset | Bytes | Decoded meaning |
|---:|---|---|
| 0 | `0d` | Tag 13: compact TRAFFIC |
| 1 | `02` | Measured at switch 2 |
| 2–3 | `0c 00` | Second 12 |
| 4 | `01` | One cell |
| 5 | `03` | Customer 3: third row of CUSTOMERS |
| 6 | `02` | UDP, ordinary ingress bucket |
| 7–8 | `2c 01` | 0x012c = 300 packets |
| 9–11 | `e0 93 04` | 0x0493e0 = 300,000 bytes |

This says 300,000 bytes in approximately one second: **2.4 Mbit/s**, using `bytes × 8 / 1,000,000`. The record itself is only 12 bytes. Change the first byte to `10` and the identity field means host port 3 instead, which would be an unusual host-port value in this topology: tags determine semantics, not just sizes.

### Worked example: IPv4 addresses are also little-endian integers

The address 10.11.92.0 has numeric value `0x0a0b5c00`. Its four on-wire bytes are `00 5c 0b 0a`, followed by `18` for prefix length 24. Decode the little-endian integer first, then format its big-endian octets into dotted decimal. Reading the raw four bytes directly as dotted decimal reverses the address.

A one-row customer list for this range is:

```text
03 01 00 5c 0b 0a 18
```

### Worked example: compact latency quantization

Wire percentile values are in units of **10 microseconds**. A measured 1,237 µs becomes integer 123 (`7b 00`), and decoding produces 1,230 µs. Division rounds down. The in-memory `PortLatency` fields are in microseconds, so do not multiply an already decoded value by ten again.

### ROUTES bitmap

| Bit | Decoded port |
|---:|---:|
| 0 | Not listed by `port_list()` |
| 1 | 0 |
| 2 | 1 |
| 3 | 2 |
| 4 | 3 |
| 5 | 100 |
| 6 | 101 |
| 7 | 102, also standing for higher host ports |

Bitmap `0x0a` = bits 1 and 3 = ports 0 and 2. It does not mean port 10. This compact encoding deliberately loses individual identity for higher host ports.

### Saturation, rather than wraparound

Compact byte counts saturate at **16,777,215** (u24 maximum). Traffic packet counts saturate at **65,535**. Compact latency count saturates at **255**, and each percentile saturates at **655,350 µs** after quantization. Compact ports saturate at 255. A saturated count is a ceiling-limited representation, not proof the underlying value equaled the maximum.

A 10 Mbit/s link carries 1,250,000 bytes in one second, comfortably below u24 capacity. That rationale does not make the format safe for arbitrary higher rates or longer aggregation windows.

### Parser behavior and compatibility

`Record::decode` reads one tag, consumes that tag's fields, and repeats. It stops at the first unknown tag or incomplete record and returns the complete prefix. It does not scan forward to resynchronize and does not return an explicit parsing error to its caller.

Therefore a stale detector can silently read only the beginning of a newer log. A seemingly valid partial result does not prove the entire file parsed. Rebuild detectors after format changes, and compare expected record coverage when diagnosing a false answer.

## 6. Compression and reconstruction

Truth-mode `PORT_TRAFFIC` uses change reporting. It sends a cell when it starts, stops, or changes sufficiently from the last sent value, sends that move again the following second, and refreshes active cells every 10 seconds. Packet or byte movement must exceed its 10% threshold and the relevant small-value floor. This is an approximation policy, not lossless compression of exact per-second counts.

An unchanged second still has a traffic record, possibly with zero explicit cells. The offline reader carries the previous cell into that existing record. A zero-valued update stops the held cell and is then removed from displayed traffic. At refresh seconds, old held state is cleared; cells absent from that refresh do not remain active. New-pair class-4 cells are never held forward.

```text
Raw PORT_TRAFFIC at one switch:
sec 4: port 100 / TCP = 100 packets
sec 5: no explicit update for that cell
sec 6: port 100 / TCP = 0 packets

After held-cell expansion:
sec 4: 100 packets
sec 5: 100 packets (carried estimate)
sec 6: no active cell
```

An absent **record** is different from an empty **record**. The reader does not fabricate whole missing seconds. A missing second can indicate a report/write loss or omitted build coverage; do not turn it automatically into zero traffic. Repeated changes and refreshes improve recovery but cannot guarantee it if successive reports are lost.

Then `resolve::by_customer` maps `(switch, host_port)` to an address using `HOSTS`, and chooses:

1. The longest matching range in CUSTOMERS.
2. If no contract range matches, a new /24 for the observed address.
3. If the port is unnamed, a synthetic `0.0.S.P/32` identity containing switch and port.

It appends new identities as needed, converts PORT_TRAFFIC into TRAFFIC, and sums cells within a record that resolve to the same customer/class, with saturation. More than 255 resolved identities is an error. `log_views::decode` invokes this resolver and panics on that error.

## 7. How truth logging scales down for egg claims

A truth run asks “what is happening across the network?” A claim asks “is this particular phenomenon present?” The logging program is compiled differently for those questions, while keeping a shared format and decoding library.

| Build / Make target | Logger | Sources and retained evidence | Main reduction |
|---|---:|---|---|
| Default / `make logger` | S7 | Broad network observations; links, routes, TTL, per-host-port ingress/egress and other modalities | Discovery coverage, 64 KB budget |
| `logger-claim` | S7 | Broad baseline traffic, pairs, latency, silence/recovery, capacity and drops | No default links/routes/TTL; customer-based traffic; 24 KB budget |
| `logger-delay` | S1 | S1 and S2: LATENCY, LINKS, CAPACITY | Two source switches and three modalities; retains their port rows, not just one row per switch |
| `logger-linkfail` | S1 | Ends of links 0–1, 10–11 and 1–6: SILENT/HEARD, plus customer DROPS on watched ports | Sparse state transitions; history repeated every 2 s |
| `logger-portstats` | S12 | Ends of links 12–13 and 6–7: matching-port LINKS, DROPS, LATENCY; whole initial CAPACITY rows | Select source switches and individual link-facing ports |
| `logger-traffic` | S3 | S2 and S8: TRAFFIC; customer list from logger | Two sources, one time-series modality; pinned 10.11.92.0/24 range |
| `logger-traceroute` | S4 | All switches: MINTTL rows only when TTL ≤ 8 | Value threshold and one modality |

These are local feature names and hypotheses, not proof that every corresponding egg claim succeeded. In particular, existing detector notes report that the traceroute hypothesis failed on the server despite passing local worlds. Capturing a real pattern does not establish that it distinguishes an egg from normal customer behavior.

### Four separate budgets benefit from narrowing

1. **Counter/timer size:** source-local counting avoids making every switch carry per-customer arrays for an arbitrarily large global contract. Timer inputs have a limited serialized size.
2. **Controller events:** fewer reports, fewer duplicates, and fewer new-pair/host punts leave capacity for useful observations.
3. **Transport:** smaller, less frequent reports spend fewer export tokens and queue slots.
4. **Final log:** fewer rows and modalities keep evidence under the claim cap.

Choosing a logger near the measured link reduces the transport path. Choosing a quiet logger avoids crowding out its own keepalive observations. S12, for example, is an endpoint of 12–13; its own measurements do not need a report trip, while other selected endpoints are nearby. That is a reliability choice as well as a byte-saving choice.

### Why the two claim files must be paired

`switch.wasm` determines what evidence survives. `detect.wasm` determines how that evidence becomes a yes/no answer. A detector requiring LINKS cannot recover them from a baseline claim build that omits that instrumentation. A route-based detector cannot assume every claim includes ROUTES. Decode support for a tag is not a promise that a given switch build emits it.

The server tests a claim against an eligible egg's ten fixed runs; one wrong answer fails that egg. A claim wins at most one egg, so a broad detector does not collect several wins in one upload. The intended workflow is one hypothesis, sufficient narrowly selected evidence, and one detector.

### Build features are additive

The intended specialized builds disable defaults:

```sh
# From the repository root:
make logger-delay

# Equivalent explicit build:
cd examples/our_logger
cargo build --release --target wasm32-unknown-unknown --lib \
  --no-default-features --features switch,delay --target-dir target/delay
```

Simply adding `--features delay` without `--no-default-features` also retains default `routes` and `ttl` instrumentation. Multiple specialized features can combine filters in surprising ways. Use the Make targets rather than treating features as interchangeable runtime modes. Separate target directories prevent one variant from overwriting another variant's artifact.

Practice changes logger location to S1 and, for claim builds, uses the 16 KB budget. Source-selection rules for specialized hidden-grid hypotheses are not automatically rewritten to match a different practice topology.

## 8. Log caps and late latency

| Run type | Harness cap | Normal matching logger self-limit |
|---|---:|---:|
| Truth | 65,536 B | 65,535 B |
| Hidden claim | 24,576 B | 24,575 B |
| Practice claim | 16,384 B | 16,383 B |

The simulator accepts or rejects a whole write. A write that does not fit is not truncated, and a later smaller write can still fit. The logger also performs a local size check before emitting the action. Its local accounting tracks intended writes, not an acknowledgement from the simulator; compile/run budget mismatches can still produce refused writes.

The self-limit is selected by actual feature conditions: `links` without `delay` or `portstats` selects the truth-size limit; otherwise `practice` selects practice size; otherwise claim size. Default truth plus `practice` therefore retains the truth-size limit. The cap is not inferred from a filename.

All LATENCY records enter a holding buffer, including latency-bearing claim modes. At **39.2 seconds**, the logger begins flushing them, prioritizing even-numbered windows before odd-numbered windows, each in time order. The loop targets about 3,000 encoded bytes per timer (a final whole record can cross that loop threshold), while preserving a **2,048-byte reserve** under the local log limit for other records.

Consequences:

- Time-series volume and state changes tend to survive ahead of latency.
- Missing latency may be intentional budget prioritization, not absence of keepalives.
- File order is visibly nonchronological.
- A run that ends before the hardcoded flush point may have no written latency even though the switches measured it.
- The logger assumes a roughly 40-second run; end-of-run buffering is not a generic arbitrary-duration finalization mechanism.

The harness does not give an automatic final timer after the run ends. Pending partial windows, queued reports, and held records can remain unwritten. Never infer complete run coverage just from a clean end of the file.

### Worked size examples

These are arithmetic illustrations, not measured claims:

- 20 compact traffic cells: `5 + 7×20 = 145 B` per record.
- Two sources sending those records for 39 windows: `2×39×145 = 11,310 B`, before customer lists or other records.
- One selected LINKS port: `5 + 4 = 9 B` per second per source.
- One selected LATENCY port: `5 + 9 = 14 B` per window per source.
- One selected DROPS port: `5 + 10 = 15 B` when such a record is emitted.
- One silence event: 9 B in the log. Repeated linkfail reports cost network traffic, but the logger deduplicates identical link-event encodings so that event is written once.

The 8-byte report envelope and flooded copies consume transport resources but not team-log bytes. Empty traffic records still cost 5 bytes each. A tiny final log does not by itself establish low controller or network overhead.

## 9. Reading the output correctly

Build the native printer and read an existing team log:

```sh
# Run from repository root.
make print-tool
examples/our_logger/target/release/print submissions/run1/team.log --detail

# Optionally add --names /path/to/customers.txt for customer names.
```

The printer decodes records, expands held traffic, resolves host ports, and renders tables. `--detail` adds per-window latency, route entries and reconstructed link-load/delivery information. Its reconstruction combines traffic, routes and drops, then compares those estimates to measured LINKS and egress counters. Those estimates have assumptions such as equal shares across split routes; they are not direct packet traces.

Detector code normally uses:

```rust
let records = log_views::decode(log);
// Read the relevant view(s), then apply the egg-specific rule.
```

The views organize customer traffic, connections, capacity, latency, drops, TTL, link states, interface counters and load. They do not restore evidence that was never measured, filtered out, dropped in transport, clipped by saturation, or refused at the cap.

### A practical interpretation checklist

- Which exact switch build produced this file? Which tags and source switches should exist?
- Is a field a customer ID, host port, neighbor ID, bitmask, packet count, byte count, or delay unit?
- Does the timestamp label a window start, window end, last heard time, or recovery observation?
- Does a missing row mean no change, zero activity, no samples, a filtered modality, or missing evidence?
- Are sequence-zero buckets included once, egress kept separate, and class-4 counts excluded from volume?
- Are truth ACK identities being interpreted with per-port semantics?
- Could congestion, controller overload or normal background explain the same signal?
- Has the parser consumed the expected coverage, and was the detector rebuilt for the emitted tags?

## 10. Source map

This guide follows executable code where comments disagree.

| Source | What to inspect |
|---|---|
| [Logger implementation](../examples/our_logger/src/lib.rs) | Constants, feature filters, TinyVM program, `Record::encode`, `Reader::record`, `originate`, `flood`, `on_report`, `watch_links`, counter windows and latency flush |
| [Feature definitions](../examples/our_logger/Cargo.toml) | Defaults and dependencies such as `delay → links`, `traceroute → ttl` |
| [Held-cell reconstruction](../examples/our_logger/src/held.rs) | Carry-forward, zero updates, refresh boundaries and split-record handling |
| [Host/customer resolver](../examples/our_logger/src/resolve.rs) | Longest-prefix mapping, fallback identities, saturating merges |
| [Printer](../examples/our_logger/src/bin/print.rs) | Names, tables and model-based load reconstruction |
| [Detector views](../examples/our_detectors/log_views/src/lib.rs) | Shared decoding entry point and modality modules |
| [Simulator team-log implementation](../src/team_log.rs) | Logger ownership and whole-write acceptance |
| [A3 API](a3-logging.md) | Harness forwarding, observation/export budgets, reports and detector execution |
| [Submission rules](../SUBMITTING.md) | Truth/claim caps, paired uploads and ten-run claim evaluation |
| [Makefile](../Makefile) | Exact build feature combinations and separate output directories |
| [Detector workflow notes](../examples/our_detectors/DETECTOR.md) | Hypothesis validation, near misses and known failed-claim lessons |

Known comment traps: MINTTL's old five-second wording conflicts with the current one-second constant; “unnumbered” means `seq == 0`; linkfail's short feature description omits its current DROPS evidence; the plain claim build is narrower than truth but still much broader than specialized claim builds.
