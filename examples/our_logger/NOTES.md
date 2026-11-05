# our_logger: working notes

How to build, run and read our_logger, and what the A3 harness and
simulator actually do, much of it learned from `src/` rather than the
docs. `DESIGN.md` is the why of each choice; this file is the how, and
the facts behind it. The source paths below are in the simulator crate
(`src/`), unless they start with `examples/`.

## Files

| Path | What |
|---|---|
| `examples/our_logger/src/lib.rs` | The switch program (data plane in TinyVM text, controller in Rust), and the log format and decoder (`Record`) |
| `examples/our_logger/src/bin/print.rs` | `print`: decodes a team log into tables, and rebuilds link load to check it |
| `examples/our_logger/DESIGN.md` | Every design decision, tagged [user] or [claude], and measurements |
| `examples/our_detectors/` | One crate per egg (`egg21_broken_link`, `egg22_long_pause`, `egg23_scanner`) plus `log_views`, shared readers over `Record` |
| `scripts/make-grid-world.py` | Moves a practice world onto the hidden 3x5 grid |
| `scripts/practice-check.py` | Scores a switch + detector on one egg's 10 practice claim runs, as the server would |
| `scripts/stress-check.py` | Checks a run for anything that overflowed (used by `make stress`) |
| `worlds/practice/` | The practice network: `truth/run-{a,b,c}.toml`, `egg2{1,2,3}/run01-10.toml`, `answers.toml` (which runs have the egg, and at what load) |
| `docs/a3-logging.md` | The A3 API: reports, the log, the detector. `docs/tinyvm.md`, `docs/switch-programs.md`, `docs/LIMITS.md` for the data plane |
| `SUBMITTING.md` | The hidden network (3x5 grid, switches 0-14) and the caps |

## Builds and features

`examples/our_logger/Cargo.toml` features. Default: `switch`, `links`,
`routes`, `ttl`.

| Feature | Effect |
|---|---|
| `switch` | The wasm exports. Off for detectors, which link the crate only to decode the log |
| `links` | LINKS records (bytes in on each switch port, every second; stage 7, `C_LINK`). Also selects the 64 KB log limit |
| `routes` | ROUTES records (each customer's ports at every switch, on change), and TRAFFIC egress cells (class 0x40). Stage 8, `C_ROUTE` |
| `ttl` | MINTTL records (lowest TTL in on each port every 1 s). `C_TTL`, counted in stage 6 |
| `practice` | Logging switch S1 (else S7), and a 16 KB limit for a claim build (else 24 KB) |
| `traceroute` | Egg 30's claim: turns on `ttl`, S4 logs, every switch sends only MINTTL rows at TTL 8 or under; no PAIRS, no CUSTOMERS |
| `ladder` | Egg 34's claim: two stages count host-port UDP at TTL 0-7 and each sender's in-order steps (`src/ladder.rs`); S4 logs and only S4 sends, only HOST_TTLS; no PAIRS, no CUSTOMERS |

What each build does:

| make target | Features | Logs at | Writes at most | Use |
|---|---|---|---|---|
| `logger` | default | S7 | 65,535 B | Hidden-network truth runs; `make stress` |
| `logger-claim` | `switch` | S7 | 24,575 B | Hidden-network claims (submit this) |
| `logger-practice` | default + `practice` | S1 | 65,535 B | Practice truth runs (`make truth`) |
| `logger-claim-practice` | `switch,practice` | S1 | 16,383 B | Practice claim runs (`make check`) |

- Each build has its own `--target-dir` under `examples/our_logger/target/`
  (`claim`, `practice`, `claim-practice`; `logger` uses the default), so
  none overwrites another's wasm.
- **A practice build on the grid, or a grid build on the practice
  network, logs nothing at all.** The practice worlds have only S0-S5, so
  with LOGGER = 7 no switch asks for the log.
- `LOG_LIMIT_BYTES` (lib.rs) is one byte under the cap. The logging switch
  counts what it writes and skips a record that would pass it. Later,
  smaller records still go in, and the simulator never refuses a write.
  The caps: truth 64 KB, claim 24 KB, practice network 16 KB.

## make targets (repo root)

| Command | What |
|---|---|
| `make` | Everything: sim, all four logger builds, print, detectors |
| `make sim` | `target/release/competitive_net_sim` and `simlog_dump` |
| `make truth` / `make truth-a` (b, c) | Practice truth runs at load 1.0 / 1.25 / 1.5. Writes `runs/run-X.team`, `runs/run-X.simlog` and `runs/names-X.txt` |
| `make print RUN=a` | `print` on `runs/run-a.team` with its names (`RUN=stress` for the stress run) |
| `make print-server TEAM=x.team NAMES=customers.txt` | Print a truth log the server sent back |
| `make stress [STRESS_WORLD=… STRESS_LOAD=1.6 DURATION_MS=50000]` | Grid-converted world, long and loaded, then `stress-check.py`. Exits 1 if anything overflowed. Writes `runs/stress.toml`, `run-stress.team`, `run-stress.simlog`, `stress.out` and `stress.dump` |
| `make check` / `make check-21` (22, 23) | `logger-claim-practice` with that egg's detector, on its 10 practice runs |
| `make practice-check SWITCH=s.wasm DETECT=d.wasm [EGG="21 23"]` | Any two programs |
| `make test` | our_logger tests (default and `switch`-only builds) and every detector crate |
| `make clean` | Drop `runs/` and the logger and detector `target/` dirs |

## The simulator by hand

```sh
target/release/competitive_net_sim run-world W.toml --load-scale 1.5 \
    --program switch.wasm --team-log X.team --log X.simlog
target/release/competitive_net_sim detect detect.wasm X.team      # prints true/false
target/release/simlog_dump X.simlog                                # the trace, one event a line
target/release/simlog_dump X.simlog | grep ' customer ' > names.txt  # stands in for customers.txt
examples/our_logger/target/release/print X.team --names names.txt [--detail]
python3 scripts/make-grid-world.py worlds/practice/truth/run-c.toml grid-c.toml
```

- `run-world`'s stdout ends with each app's sent and received counts.
  Those are the ground truth for checking TRAFFIC ingress and egress.
- **What `simlog_dump` shows:** switch-level events only. These are
  "sample reason N" (punts), "log write N B" (with "LOST (log full)" when
  a write is refused), "refused at port N" (a packet dropped at an
  output port), "queues port …", "link LN FAILED", "is the logging
  switch", and the customer lines.
- **What it doesn't show:** per-packet hops. To check a path, use the
  harness's routing rule (below), which is the ground truth in any world
  without `[[harness.route]]` overrides.
- **"refused at port"** is `LogEvent::DroppedAtPort` (`src/sim.rs`
  `log_port_drop`). Two causes:
  - the link has failed (`sim.rs` ~620);
  - the queue is full: for a report, the 4-packet report queue (~630-656).

### World file knobs (TOML)

| Where | Knob |
|---|---|
| `[params]` | `duration_ms` (40000), `link_capacity_mbps` (10), `link_latency_us`, `queue_capacity_bytes`, `control_delay_us` (2000) |
| `[harness]` | `keepalive_ms` (100), `log_cap_bytes` (65536 in truth worlds, 16384 in practice claim worlds), `report_queue_packets` (4), `report_max_bytes` |
| `[harness]` overrides, in `src/world.rs` | `[[harness.route]]` (`switch`, `prefix`, `via`, `backup`, `split`) and `[[harness.keepalive_gap]]` (silences one direction's keepalives while data flows). No practice world uses either; hidden ones might |
| `[[plant]]` | The eggs, e.g. `kind = "fail"`, `a`, `b`, `at_ms` (link 1-2 fails at 16-17 s in the truth runs) |
| `[[app]]` | `id`, `switch`, `prefix`, `hosts`, `name`, `preset`, `rate_mbps`, `peer`, `size_bytes`. Optional `ttl_start` / `ttl_ladder` set the starting TTL (default 64) |

`--load-scale` multiplies the customers' rates. The hidden runs' loads
are 1.0, 1.25 and 1.5, like the practice truth runs a, b and c.

## The print tool

`print run.team --names customers.txt [--detail]`. `--names` takes any
line holding a range and a name; it warns if a logged range has no name.
The sections, in order:

1. Customers (CUSTOMERS record).
2. Data entering the network, in kbit/s per customer per second
   (ingress only; egress cells are left out).
3. Packets sent / acks back, per second.
4. Packets with no sequence number. Only each flow's first packet;
   this does not find planted traffic.
5. New connections per customer per second.
6. Per customer: where it sends from, where its acks come back, and its
   traffic by class.
   With `--detail`, a block per customer: every second's packets, kbit/s
   and average B/packet for each class (other, tcp, udp, ack), in
   (where sent) and out (egress to a host).
7. Latency: a matrix of each link's worst p99 (`*` = silent for a
   window), then p99 per window for every directed link.
8. New connections by source host: destinations, whose ranges, the most
   in any 5 s. This is the scanner (egg 23).
9. Link capacity per port.
10. Bytes in per switch port: LINKS mean, min and peak, against
    capacity.
11. Packets refused per port: customer and report.
12. Seconds whose TRAFFIC never arrived, which means a lost report.
13. **Routes:** each customer's path per direction, from where it
    enters, and every change. `|` = a split, `loop` = it came back to a
    switch, `?` = no route reported there.
14. **Link load rebuilt** from TRAFFIC + ROUTES + DROPS, against
    LINKS:
    - per directed link: measured, rebuilt, keepalives, error;
    - the worst seconds;
    - a summary line, and KB dropped, met no route, or looped.
15. **Delivery to hosts:** ingress, egress (measured), rebuilt, error.
16. Link silence (SILENT / HEARD).
17. **Lowest TTL in** per (switch, port) per 5 s window.
    Then HOST_TTLS: each second's host-port UDP packets at TTL 0-7,
    their total, how many TTLs were lit, and how many were steps.
18. Footer: log bytes, bytes decoded, and records by kind.
    `!! trailing bytes did not decode` means a tag this build of print
    doesn't know, or a cut record.

## The log format

See the header of `lib.rs`. Each record is led by a tag, and
little-endian.

| Tag | Record | Fields |
|---|---|---|
| 1 / 2 | SILENT / HEARD | switch, neighbour, port, at_ms |
| 3 | CUSTOMERS | (prefix, len) per customer; `cust` k+1 = row k, 0 = no range |
| 4 | TRAFFIC | switch, sec, cells (cust, class, pkts u16, bytes u32). Class 0 other, 1 tcp, 2 udp, 3 ack (credited to the customer it acks), 4 new connections. Bit 0x80: seq read 0. Bit 0x40: egress (leaving to a host here) |
| 12 | LATENCY | switch, end_s, per port: port u8, neighbour u8, count u8, then p1, p50, p99 as u16 in 10 µs (saturating). 9 B a port. The decoder gives µs back |
| 5 | LATENCY (old) | 17 B a port (port u16, count u16, delays u32 µs). Decoded, never written now |
| 6 | PAIRS | switch, sec, (src, dst) of each new connection |
| 7 | CAPACITY | switch, (port, kbps) |
| 8 | DROPS | switch, sec, (port, customer pkts, report pkts) |
| 9 | LINKS | switch, sec, (port, bytes in) |
| 10 | ROUTES | switch, sec, (cust, dir, ports bitmask). Bit i = idx i: 1-4 switch port idx-1, 5-7 host port 100+idx-5. Dir 0 data, 1 acks. On change, and the whole table every 10 s |
| 11 | MINTTL | switch, end_s, (port, min ttl). Port 100 = any host port. Every 1 s |
| 27 | HOST_TTLS | switch, end_s u16, steps u8, n u8, then n counts u8 (all saturating): UDP packets in on any host port at TTL 0..n-1, after the switch takes 1. `steps` is how many of them came at the TTL just above their sender's last one at TTL 0..n-1 (n-1 wraps to 0). `ladder` only, every 1 s with any count non-zero; 14 B for n = 8 |

**`Record::decode` stops at the first unknown tag.** A detector or tool
built before a tag existed reads only up to that tag's first record and
answers from the rest as if it were missing. Rebuild the detectors
(`make detectors`) whenever a tag is added; `make check` does this
itself. `scripts/stress-check.py` has its own decoder, which needs the
same update. It does not know HOST_TTLS, which only the `ladder` build
writes and `make stress` never runs.

## The harness: how A3 forwards (src/harness.rs, src/world.rs, src/sim.rs)

- **The harness forwards every packet.** The program runs on a *copy*
  of each one: its counters and registers keep what it writes, its
  punts become samples, and what it does to the packet itself is
  ignored. The pipeline delay is the same whatever the program, so extra
  stages cost nothing.
- **Routes are computed once, when the world loads**
  (`harness_runtime`):
  - each hop takes the shortest path, lowest neighbour id on a tie;
  - each hop has one fixed backup: the shortest path with only that
    hop's own primary link removed.
- **Nothing reconverges.** `harness_port` swaps in the backup only at a
  switch whose own primary link is down. Every other switch keeps its
  route.
- **Forwarding loops:** a backup is not checked to be loop-free. When
  link 1-2 fails on the grid, S2's backup toward S0 is S7. But S7's
  shortest path to S0 ties between S2 and S6, the lower id wins, and S7
  sends the packet back to S2. S1 and S6 do the same.
  - Packets go round until their TTL (64) runs out or they are dropped.
    Both directions of both links fill at ~9.8 Mbit/s.
  - A loop shows in ROUTES as a packet sent back out the port it came in
    on, and in MINTTL as TTL 0-1.
  - In real-network terms, S7 is not a loop-free alternate for S2:
    dist(S7, S0) < dist(S7, S2) + dist(S2, S0) fails, since 3 < 1 + 2
    is false.
- **`harness_egress`:** the pipeline can read the harness's chosen port
  as port + 1 (0 = none) via `load rX, harness_egress`. It is 0 for a
  keepalive and for a report.
- **Host ports** are 100 + the app's index among the apps on its switch
  (`World::app_port`). An app's first packet is an announcement to its
  own switch: it comes in on its host port, leaves by the same port,
  and ends there.
- **Keepalives:** every `keepalive_ms` (100), out of every switch port.
  They are 64 B, `kind` 5, payload `Keepalive { switch, port, seq,
  sent_ns }`, and never TTL-decremented. A saturated link loses some,
  which gives false SILENTs; a failed link loses all of them.
- **TTL:** customers start at 64. The harness takes 1 at each switch
  *before* the program sees the packet, and drops a packet that arrives
  with TTL 0. So the first switch sees 63, and 64 minus what a switch
  sees is the hops taken.
- **Planted traffic** (the eggs' packets) is disguised in the program's
  copy:
  - `app_id` and `flow_id` read 0;
  - the sequence number is renumbered 0, 1, 2 … like any stream.
  So `seq == 0` catches only each flow's first packet. Find plants by
  behaviour: size, number of destinations, timing.

## Reports, punts and the log (docs/a3-logging.md, and measured)

- **Every punt goes through the event budget:** 80 events/s per switch,
  `punt_backlog` waiting, and one more is lost. This includes every copy
  of a report reaching a switch, and every keepalive. On the grid a
  flood lands ~3 copies on a degree-4 switch, so one report per timer
  (bundled up to 805 B), never one per record.
- **The export budget** is a token bucket per switch. A report the
  bucket can't cover is not sent.
- **Reports ride behind customers,** in a 4-packet second queue on every
  port. It drains only when the customer queue is empty, so on a full
  link it overflows ("refused at port").
- **Refused copies are usually harmless:** the flood sends redundant
  copies, and origin/seq dedup keeps one.
  - Measured on practice run-c at 1.5 (S1 logging): 67 refusals on the
    failed link 1-2, and 52 on Steam's full S3-S4 link. Not one record
    was lost.
  - The flood still sends out of a port the switch knows is SILENT. A
    cheap fix, not yet made, is to skip it.
- **The logging switch:** every switch's first timer comes at t = 0, in
  switch-id order. The first to return `name_logging_switch()` keeps the
  log. Write CUSTOMERS on the next timer.
- **The cap:** a `log_write` past the cap is lost whole (we stay under
  it ourselves).
- **LATENCY goes in last.** The logging switch holds all of it and from
  39.2 s writes it, 3,000 B a timer: even windows first, then odd ones,
  stopping 2 KB short of the limit. So in a log, LATENCY records come
  at the end, and a full log loses the odd windows first. A run shorter
  than ~39.2 s has no LATENCY.
- **A call may return at most 4,096 B of encoded actions**
  (`docs/LIMITS.md`). Beyond that the call is rejected, so spread big
  writes over timers. No timer fires at the run's end, so whatever is held
  back to a later boundary is never written.
- **Timers** fire `control_delay` (2 ms) after the asked-for delay. Aim
  at the next 100 ms mark (`TICK - now % TICK`), or a second will now
  and then hold 9 ticks.

## The data plane (TinyVM): limits that bit us

- **At most 8 stages** (`tinyvm::MAX_STAGES`); the loader refuses more.
  our_logger uses all 8 in the truth build:
  1. lookup;
  2. pkts;
  3. bytes;
  4. pair register;
  5. new-connection count + punt;
  6. punts + TTL histogram;
  7. LINKS;
  8. ROUTES.
- **One memory resource per stage** (a table, register array or counter
  array; several accesses to the same one are fine). This is the TinyVM
  spec. `tinyvm::validate` checks it, but the simulator never calls
  `validate` on a loaded program, so it is not enforced. We keep to it
  anyway.
- **ALU ops:** add, sub, and, or, xor, eq, lt and const. There is **no
  multiply or shift**, so `x * 16` is four doublings (`add r, r, r`).
  `max_alu_ops` and `max_memory_accesses` per stage are declarations;
  the simulator does not enforce them. Max 64 instructions per stage.
- **Branches:** `bif rX -> N` jumps to absolute instruction N (counted
  from 0) of the same stage, forward only. An unconditional jump is
  `bif` on a register known to be non-zero.
- **Registers `rN`** reset between stages. **Metadata `mN`** persists
  across stages; unset reads 0, and a table miss leaves it unset.
- **Counters:** the controller reads them only through the timer, which
  carries every declared counter array in full on every tick. A timer's
  input must fit in **4096 bytes**, or the switch dies. This is not in
  LIMITS.md; two 4096-slot arrays killed every switch at t = 0.
  - Values are postcard varints: 1 B for 0, 3 B up to 2^21, 4 B up to
    2^28. Keep the total slots in the hundreds.
  - `the_program_assembles_and_fits_a_timer` checks the worst case
    against 4096 - 512 B.
  - An index past the end of a counter array is a silent no-op.
- **The controller cannot read registers, nor clear them.** A per-window
  minimum or maximum therefore has to be a counter histogram (as
  MINTTL is), not a register.
- **Packet fields:** `ip_src`, `ip_dst`, `ip_proto`, `ip_ttl`, `dscp`,
  `src_port`, `dst_port`, `size`, `kind` (0 data, 4 ack, 5 keepalive),
  `seq`, `ingress_port`, `harness_egress`, `label_top`, `label_depth`.
  `app_id` and `flow_id` read 0 under the harness.

## Measured (details and history in DESIGN.md)

**Practice truth run-c at 1.5, each switch as logger:**
- all six logged everything;
- reports refused on the way: S1 119, S5 177, S0 191, S2 193, S3 224,
  S4 399. Hence S1 with `practice`.

**Grid run-c at 1.5:**
- log 57.7 KB;
- ROUTES matches the harness rule apart from real behaviour (the
  scanner, and routes held by customers that went quiet);
- the rebuilt link load is within 2% on 40 of 44 links. The other four
  are the loop links;
- delivery matches egress to within 0.4%.

**`make stress` (grid run-c, 1.6×, 50 s):**
- log 50,178 of 65,536 B since the 9-byte LATENCY row (63,966 B
  before), nothing lost;
- largest counter values: 61,250 packets, 61.25 MB;
- 9 punts lost to the budget at S7, but every TRAFFIC second arrived.

**Reports at load 1.0 and 1.25** (practice with S1 logging, and the
grid with S7): not one record lost, no write lost, no budget loss
except 8-9 events at S7 between 14 and 17 s.
- **Refused copies** come from two sources: failed link 1-2 (67 on
  practice, ~625 on the grid), and full report queues on Steam's path
  and the loop links (~1,600 on the grid). The flood always got another
  copy through.
- **S7 is near its event budget:** about 40 keepalive punts/s plus about
  42 report copies/s, against 80. Fewer copies into the logging switch
  (one path per origin, not a flood on all four ports) would be the fix
  if reports start to go missing.
- **One false SILENT** on the grid at 1.25: S6 port 0 (toward S1) from
  29.4 to 30.6 s. The loop fills S1→S6 and half its keepalives are
  refused, so 10 missed in a row happens about one run in five.
- **`refused at port` counts every refused packet, not just reports.**
  A report's packet id has bit 63 set.
- **Truth runs a, b and c are the same world.** They differ only in
  name and seed, and the seed is not used, so at equal load their logs
  are byte-identical.

**The claim build at the 16 KB practice cap on the grid** fills by
~16.5 s, before link 1-2 fails, so egg 21 is missed. At the real 24 KB
claim cap it is caught. A claim build should keep only what its
detector reads.

## Known gaps and traps

- **`RUN_NS = 40 s` is hardcoded:**
  - LATENCY's last window closes at 39 s; nothing after that. Its
    `delays` map is then never cleared;
  - MINTTL's windows go oddly at 39, 40 and 45 s in a longer run.
  - The smallest fix: always roll `window_end_ns` forward.
  - With the 9-byte row, LATENCY is ~470 B/s. Fixing this would add
    ~4.7 KB at 1.6× and 50 s, which fits the 15 KB spare.
- **ROUTES is per customer, not per destination.** A customer with
  several destinations (the scanner) shows the union of its ports, and
  two bits can mean destinations parting rather than a 50/50 split.
- **The link-load rebuild** stops a path where it loops, so it
  understates looped links. It assumes two bits are a 50/50 split, and
  drop shares from pass 1 ignore upstream drops.
- **Switch ports past 3** are not counted in MINTTL, LINKS (8 slots) or
  ROUTES (idx 1-4). The grid's maximum degree is 4.
- **Run-to-run differences:** reports share the wire with customers, so
  a program that sends more can shift delivery by a few packets
  (7 of 72,600 in one run). Compare builds on the same seed and
  expect tiny differences.
- **Locally, `p3-main` has a commit (`7ab4740`) not on this branch:** an
  egg 23 detector in `examples/our_logger_detect` and build-time rate
  variables, made before the team's `our_detectors`. It overlaps this
  branch's `lib.rs`.
