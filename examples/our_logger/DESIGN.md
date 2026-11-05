# our_logger: design

A wide logger for truth runs. Before we know what the eggs are, it records
what each customer sends every second, how delayed every link is, and when
a link goes quiet. `src/bin/print.rs` turns the log back into tables.
Decisions are tagged **[user]** (the team chose) or **[claude]** (chosen
while building; change freely).

## What is measured

| What | Where | How | Real-network analogue |
|---|---|---|---|
| Packets and bytes per customer per class (TCP / UDP / other / ack) per second | data plane at the switch a packet enters | LPM on `ip_src` (an ack: `ip_dst`) + counters; truth build: per host port, mapped to customers offline | sFlow/IPFIX edge counters; truth build: per-access-port IF-MIB `ifInOctets` / `ifOutOctets` |
| New connections (first packet of a source -> destination pair) per customer per second, and each pair's addresses | data plane at the switch a packet enters | a 4096-slot register of pairs seen, a counter, and a punt per new pair | NetFlow/IPFIX new-flow records; fan-out scan detection |
| One-way delay per port, p1/p50/p99 per second | controller | punted harness keepalives, `arrived_ns - sent_ns` | BFD/TWAMP probes |
| Link silence and recovery | controller | no keepalive for 10 periods | BFD down/up |

- **[claude]** Count a packet only where it enters the network: a host port
  (`ingress_port >= 100`; hosts attach at `APP_PORT` and up). Each packet
  is then counted once, and transit switches count nothing.
- **[claude]** Customer `k` of `input.customers` is index `k + 1`. Index 0
  is any source in no range: receivers' acks and anything unannounced. A
  table miss leaves the metadata unset, which reads as 0.
- **[user]** Classes are TCP (6), UDP (17) and other, not all 256 protos.
  The simulator's customers send only TCP or UDP. A full 256-wide array
  cannot work: every `on_timer` carries the counter arrays, and its input
  must fit in **4096 bytes** (not listed in `docs/LIMITS.md`). Two
  4096-slot arrays are at least 8 KB, and every switch died at t = 0. The
  class is worked out without a table: `tcp + 2 * udp`. That makes
  16 x 4 = 64 slots per array, about 1.3 KB even with every slot full.
- **[user]** Acks (packet kind 4) are a class of their own, credited to
  the customer they acknowledge: an ack is looked up by `ip_dst`, the
  sender's address. Receivers are not in the customer list, so looking it
  up by source made every ack "unknown". Each customer now shows data sent
  next to acks back, per second, and where its acks come back from (its
  receiver's switch). UDP customers get none.
- **[user]** Packets whose `seq` reads 0 are counted per customer per class
  per second, apart from the rest (a second copy of the slots, 128 in
  all; the cell's class carries 0x80). **This does not find planted
  traffic.** The simulator gives the program's copy of a planted packet a
  sequence number of its own, 0, 1, 2 ... like any stream, and strips
  `app_id` and `flow_id` (`src/sim.rs`, "nothing that marks a planted
  packet: it classifies by traffic alone"). Customers number from 0 too.
  So what lands here is the first packet of every flow, plants included:
  the scanner shows as 1 packet of 60 B at 12 s, not 50. Distinct
  destinations (a new-pair register) are the signal for a scan.
- **[user]** New connections. A data packet from a host whose (source,
  destination) pair is new is counted for its customer (class 4 cells,
  exact) and punted, so the controller learns both addresses (PAIRS
  records, one per second per switch). Acks are left out. The register is
  indexed by `(src + (dst xor 0xA5A)) and 0xFFF`: the TinyVM has add, and,
  xor but no shift, so this is as good a mix as it can make, and the xor
  keeps A->B and B->A apart. The controller cannot clear a register, so a
  pair is new once per run; two pairs can share a slot by chance, which
  makes the second look old. Punts cost one per connection, never one per
  packet. **[claude]** This is where the scanner shows, not in `seq`.
- **[user]** Every customer of a truth run is counted, however many
  there are. Run 1's contract had 32, and with room for 15 the other 17
  (1.6 of its 3.3 MB/s) were one "unknown"; none may be. **[claude]** So
  the truth build (`routes`, `BY_PORT`) counts TRAFFIC and new
  connections by host port, not by customer, as a switch keeps interface
  counters per access port (IF-MIB). A packet takes the block
  `4 * (port - 100)` of the host port it enters by, and in the egress
  copy that of the one it leaves by. Each port is named by the first
  address seen through it (HOSTS), as a switch learns its hosts
  (ARP / LLDP). `src/resolve.rs` gives a port the longest contract range
  holding its host, else the host's /24, else `0.0.S.P/32`, and turns
  PORT_TRAFFIC back into TRAFFIC; print and `log_views::decode` read it
  that way. Up to 255 customers and hosts, the most a cell numbers.
  Claim builds keep 15 customers by LPM, so their logs keep their size.
  - **[claude]** The limit is now host ports at one switch:
    `MAX_HOST_PORTS` is 16, and any higher share one more block, logged
    as port 255 (`OVERFLOW_PORT`). Run 1 had at most 12 at a switch (S7).
    The timer set it: the test's model of a full one is 3,493 B at 16 of
    the 3,584 B it allows, and 3,607 B at 17.
  - **[claude]** A port is named from its first packet, then every
    65,536th (`HOST_SAMPLE_MASK`, punt reason 4), not every packet:
    punts share the 80 events a second with keepalives (BFD and sampled
    flow export share a CPU budget the same way). A port at 1 Gbit/s of
    full packets costs ~1.3 a second. HOSTS goes out when a port is first
    named and every 10 s, as ROUTES does, so a lost report does not leave
    a port unnamed.
  - **[claude]** A per-port count cannot credit an ack to the customer it
    acknowledges: it lands on the port it enters by, the receiver's, so
    the receiver's /24 shows its acks and the sender's customer none.
    Claim builds keep the **[user]** rule above. Egress cells are keyed
    by the port a packet leaves by, the receiver's too.
  - **[claude]** ROUTES still number customers from the table, so the
    truth build keeps room for 40 there (`MAX_CUSTOMERS`); a customer
    past 40 has no routes. CUSTOMERS lists the whole contract.
  - **[claude]** A port's cell is sent only when it moves: it starts or
    stops (a zero cell), or its packets or bytes change by more than
    10% (`HOLD_PCT`) and a packet. Each move is sent again the second
    after, and every cell every 10 s (`TRAFFIC_REFRESH_S`), so a lost
    report costs only its own second. `src/held.rs` repeats a held cell
    to the seconds between, so a reader sees every cell every second, to
    within 10%. New-connection cells are always sent. Reports cross the
    network and some never arrive (see below), so sending only changes
    once, as gNMI ON_CHANGE does over TCP, would lose a port until the
    next refresh. The repeat and the refresh stand in for TCP: a
    gNMI ON_CHANGE subscription with a heartbeat, or an RMON alarm that
    fires on a threshold crossing. With 72 customers TRAFFIC filled the
    log at 25 s of 40; it now lasts the run. Logs from before this
    change have no zero cells, so this reader holds their stopped cells.
  - **[claude]** A stage may touch one memory resource, so the port
    count (`R_HOSTS`) has the last stage, and the new-pair punt (reason
    3) moved there with it (as a P4 target places one register per
    stage). A new pair's first packet is now counted in TTL, LINKS and
    ROUTES too; the early punt used to stop it before them.
- **[user]** Latency is summarised per 1 s window (was 5 s; `WINDOW_NS`).
  A port hears about 10 keepalives a second, so p1 and p99 are close to
  that second's minimum and maximum. Windows end at 1, 2 ... **39 s**,
  not 40: no timer fires at the run's end, and
  reports need time to reach the log. `RUN_NS = 40 s` comes from the
  handout. Each row carries `n`, the keepalives heard. A full link loses
  keepalives, so its percentiles describe only the ones that got through,
  and `n = 0` with a neighbour we know means the link was silent all
  window.
- **[user]** A LATENCY row is 9 B, not 17 (tag 12; the old tag 5 is
  still decoded):
  - port, neighbour and count are 1 byte each (ports are 0-3 or 100+,
    and a port hears ~10 keepalives a second);
  - p1, p50 and p99 are 2 bytes each, in 10 us steps (up to 655 ms; the
    worst seen is 33 ms). All saturate rather than wrap;
  - the decoder turns them back into us, so readers did not change.

  LATENCY was half the log: at 1.6x for 50 s on the grid it fell from
  32,097 B to 18,369 B, and the whole log from 63,966 B to 50,178 B
  (15.3 KB to spare).
- **[user]** LATENCY goes in last, into whatever room is left. The
  logging switch holds every LATENCY record, its own and those in
  reports. From 39.2 s (`LATENCY_FLUSH_NS`, after the last window
  reaches it) it writes them, 3,000 B a timer:
  - the even windows first, so the whole run is there at 0.5 Hz;
  - then the odd ones, until the log is full.
  - **[claude]** The 3,000 B a timer is because a call may return at
    most 4,096 B of actions (`docs/LIMITS.md`). Each timer re-sorts what
    is held, so a window that arrives late goes in its proper place.
  - **[claude] Failsafe:** LATENCY stops 2 KB short of the limit
    (`LATENCY_RESERVE_BYTES`). Far switches' last second (~1 KB of
    TRAFFIC, LINKS, DROPS and MINTTL for 38-39 s) reaches S7 after
    39.2 s when the paths to it are full, so the cap always cuts LATENCY
    first, never anything else.
  - This relies on the run being 40 s (`RUN_NS`); a shorter run writes
    no LATENCY. On grid run-c at 1.6x for 40 s all 585 records go in
    (47,731 B).
- **[user]** MINTTL every 1 s, not 5 (`TTL_WINDOW_S`): ~4.7 KB at 1.6x
  for 40 s on the grid.
- **[claude]** Traffic is labelled with the second that just ended. The
  last second (39 to 40 s) is never written.
- **[user]** TRAFFIC goes out every second, even with no cells (5 B), so
  a (switch, second) missing from the log is a lost report, not a quiet
  second. `log_views::traffic::reported` lists what arrived.
- **[user]** Drops per egress port per second, from the timer's
  `port_drops`: queue 1 is our reports, the rest customer packets. Only
  ports that refused something are listed; a quiet second has no record.
- **[user]** Bytes in on each switch port per second (stage 7, counter
  array 4), reports left out: link load in both directions, for links that
  stay up but carry less, or too much.
  **[claude]** Truth build only (the `links` feature, on by default):
  on the practice network it adds ~4.9 KB, which pushes a claim log past
  16 KB. `make logger-claim` builds without it, and `make check` uses that.
  **[user]** Kept beside ROUTES (below): it measures what really crossed
  each link, so every truth run checks the load rebuilt from routes, and
  it sees loss after a congested hop, which the rebuild cannot.
- **[user]** Routes: at every switch, the ports each customer's packets
  leave by, per direction, logged **on change** at 1 s resolution (ROUTES,
  tag 10). A path is then read off the log rather than rebuilt from link
  status and an assumed routing rule, which cannot see hidden route
  overrides (a world may set `via`, `backup` or a 50/50 `split`, and the
  program is never told) and is fooled by false SILENTs. Real analogue:
  per-hop flow sampling (sFlow/IPFIX with the egress interface), the input
  to a traffic matrix.
  - **[claude]** The data plane reads the harness's choice
    (`harness_egress`, port + 1) and counts the packet in `C_ROUTE` at
    `(cust + 1) * 16 + dir * 8 + idx`: `dir` 1 for an ack (credited to the
    customer it acknowledges, so its slot is the route *toward* the
    customer), 0 for data; `idx` 1-4 for switch ports 0-3, 5-7 for host
    ports 100-102 (7 also takes any higher). The TinyVM has no multiply
    or shift: `base` is `(cust + 1) * 4`, doubled twice. A degree over 4
    would need a wider block. Stage 1 now looks every packet up, not only
    one from a host, so transit switches know whose it is.
  - **[claude]** Each second the controller turns the slots that moved
    into a port bitmask per (customer, direction) and reports only one
    that differs from the last. A customer that sent nothing keeps its
    route, so a pause or Amazon's off time is not a change. The second
    of a failover shows both ports, then the new one alone; a customer
    that goes quiet in that second keeps both until it sends again.
  - **[claude]** Per customer, not per destination: exact for one peer
    per customer. A customer's other traffic shares its slot: the scanner
    shows as Amazon's data reaching S14 (Spotify's peer) from 12 s, and,
    since it then stops, is repeated by every refresh.
  - **[claude]** Every 10 s a switch repeats its whole route table, so a
    lost report hides a change for at most 10 s.
- **[user]** Egress: a packet the harness sends to a host here (not an
  app's announcement to its own switch) is counted like ingress, in a
  third copy of the slots, and its TRAFFIC cells carry 0x40. Ingress
  minus egress per customer is its loss inside the network.
- **[user]** The lowest TTL of a customer packet in on each port of each
  switch, every 5 s (MINTTL, tag 11). Customers start at 64 (a world may
  set `ttl_start` or a TTL ladder per app), and the harness takes 1 at
  each switch before the program sees the packet. So 64 minus the TTL is
  the hops taken, and a TTL near 0 means a loop.
  - **[claude]** The controller cannot read a register, nor clear one
    each window, so the data plane keeps a counter histogram (`C_TTL`,
    slot `min(ttl, 64) * 5 + class`). The controller takes the lowest
    bucket that rose in the window. Class 0-3 is switch port 0-3, and 4
    is every host port together; a switch port past 3 is not counted.
    The count sits in stage 6, the punt stage, which touched no memory;
    all 8 stages are taken. Windows end at 5, 10 ... 35 and 39 s. It is
    the `ttl` feature, truth build only.
  - **[claude]** `C_LINK` shrank from 100 slots to 8, indexed by port
    as before (grid switches have at most 4 switch ports; a counter
    index past the end is a no-op), to make room in the timer. The
    timer-size test now leaves 512 B for the rest of the event, not a
    quarter.
- **[claude]** ROUTES and egress are the `routes` feature, truth build
  only, as LINKS is. One memory resource per stage (the TinyVM spec,
  though the simulator does not check it): egress shares `C_PKTS` and
  `C_BYTES` with ingress in stages 2 and 3, and the route count is a
  stage of its own, the eighth and last a pipeline may have.
- **[claude]** The timer aims at the next 100 ms mark rather than adding
  100 ms. An action lands `control_delay` (2 ms) after the call, so a plain
  100 ms timer runs at 102 ms, and one second in five held nine ticks: a
  10% dip every 5 s.

## Reports and the log

- **[user]** Reports flood to the logging switch, with origin/seq
  dedup, as in `broken_link`. Floods skip host ports. The logging switch
  is S7, the middle of the hidden grid. **[user]** With the `practice`
  feature it is S1, the practice network's hub. All six switches were
  tried on practice truth run-c at load 1.5, and every one logged
  everything (no lost write, no TRAFFIC second missing, no false
  SILENT). S1 had the fewest reports refused on the way: 119, against
  177 (S5), 191 (S0), 193 (S2), 224 (S3) and 399 (S4).
- Reports refused at a port (S1 logging, run-c at 1.5) are of two kinds,
  and neither cost a record:
  - S2 port 0, 67 from 18 s: the port faces failed link 1-2, and the
    flood still sends out of it (the simulator drops anything sent onto
    a failed link). The flood reaches S1 the other way.
  - S3 port 1, 52 from 14 s: Steam keeps S3-S4 full, and the report
    queue (4 packets, behind customers) overflows. Other paths carry
    the copies.
- **[claude]** The logging switch writes the CUSTOMERS record (every
  range, in index order) on its second timer, once the log is surely its
  own. That makes the log self-describing, so a truth log can be joined
  to the server's `customers.txt` by range.
- **[claude]** A timer's records go out in one report, packed up to 805 B
  (a full TRAFFIC record, the most one report carried before). Reports
  are not free of the 80 events/s: a report copy reaching a switch is
  punted to it (reason 2) through the same budget as keepalives
  (`src/sim.rs`, `send_to_controller`), and a flood on the grid lands ~3
  copies on a degree-4 switch. More records must not mean more reports.
- **[user]** The logging switch writes a report's records one at a time.
  A write past the cap is lost whole, so a bundle would take small
  records (PAIRS, SILENT) down with it. Measured on egg 21's grid world
  at the 16 KB practice cap, this cuts both ways: one write per record
  fills the log densely, so it was full at 16.5 s and the 16.1 s SILENT
  no longer fit. The old bundled writes had lost whole bundles and left
  room for it, by luck. At the 24 KB claim cap both catch it. The claim
  build logs too much for the grid either way: a claim should keep only
  what its egg needs.
- Caps, from the submission server: truth run 64 KB, claim 24 KB,
  practice network 16 KB. A log that fits in practice fits in a claim.
- **[user]** The logging switch counts what it has written and never
  passes one byte under the cap (`LOG_LIMIT_BYTES`): 65,535 B in the
  truth build (`links`), 24,575 B in a claim build, 16,383 B in a
  practice claim build. A record that would pass it is skipped by us
  rather than lost by the simulator, and later, smaller ones still go in.
- The format is in the `lib.rs` header. Records are led by their tag and
  have variable length. `Record::decode` stops at an unknown tag or a
  record cut short.
- **[claude]** TRAFFIC, LINKS and MINTTL are written short (tags 13, 14
  and 15): a byte count in 3 bytes, a port in 1. A 10 Mbit/s port moves
  1.25 MB a second, 7% of a u24, and ports are 0-3 or 100 and up, so it
  loses nothing; both saturate rather than wrap. On run 1's world it
  saves ~8.7 KB of 64, which goes to LATENCY. The old tags still decode.
  Real-network analogue: IPFIX reduced-size encoding (RFC 7011, 6.2),
  which sends a 64-bit octet counter in as few bytes as its values need.

## The `delay` build: the claim for egg 24 (S1-S2 asymmetric delay)

Truth run 1 had keepalives from S2 reach S1 in 30.05 ms and from S1
reach S2 in 2.05 ms, all run; every other link read 0.55 ms (S13-S14
25 ms, but both ways). `examples/our_detectors/egg24_asym_delay` reads
it; `make logger-delay` builds its switch, `make check-24` scores the
pair on `worlds/asym12`.

- **[user]** Log load and delay only: LATENCY and LINKS. **[claude]**
  Plus CAPACITY, one ~20 B record per switch, so the load is a fraction
  of the link's speed rather than a guessed 10 Mbit/s.
- **[user]** Only S1 and S2 make records (`DELAY_SWITCHES`). All 15
  switches' LATENCY and LINKS come to ~31 KB, over the 24 KB claim cap;
  the two ends of 1-2 come to ~4 KB, so every window fits. A
  difference on another link still reads false, since 1-2 reads even.
- **[claude]** S1 logs, not S7: it is one end of the link, so half the
  records never travel, and S2's travel one hop.
- **[claude]** No new-pair punts and no CUSTOMERS record: nothing reads
  them, and S1 and S2 need their 80 events a second for keepalives.
- `delay` turns on `links` (the LINKS counter) but keeps the 24 KB cap.
- Detector rule, in its header:
  - **[user]** Egg when the slower direction is more than 3x the faster
    and at least 5 ms slower, and only at a low load factor.
  - **[claude]** Each direction's delay is the median, over the windows
    that count, of its p1. That is the fastest of ~10 keepalives, so
    the link's own delay with little queueing on top.
  - **[claude]** A window counts when both directions heard a keepalive
    and both took in under 80% of the link's speed that second (first
    50%, but asym12 world 4 at load 1.5 runs its slow direction at 59%
    with p1 unmoved; a full link reads 99.9%). A full
    direction's queue (40 KB at 10 Mbit/s, ~32 ms) holds every keepalive
    back and would read as the egg.
  - **[claude]** At least 3 windows that count, or no.
- Real-network analogue: one-way delay probes (OWAMP, RFC 4656) between
  PTP-synced routers, read against interface utilisation
  (ifInOctets / ifSpeed), as SLA monitors do to tell a slow path from a
  busy one.

## Measured on the practice truth runs (loads 1.0 / 1.25 / 1.5)

- Log: **16,038 B** in every run (431 records: 184 traffic, 234 latency,
  10 pairs, 2 link, 1 customers), on 6 switches and 6 senders; latency is ~9.4 KB of
  it. At the hidden network's likely ceiling (15 switches, ~15 senders,
  ~40 directed ports) it scales to about 13 KB of traffic plus 29 KB of
  latency, ~42 KB. That fits the truth cap (64 KB) but is far over the
  **24 KB claim** cap: a claim build must cut it down to what its
  detector reads.
- Counts match the simulator exactly for the 39 seconds logged. Steam sent
  50,001 packets, and 39/40 of that is the 48,751 logged; Fortnite at S2
  sent 9,251, giving 9,020.
- Budgets: no punt lost to the event budget, no report over the export
  budget, no lost log write. S1, the hub, takes 34 punts/s of 80.
- 160 reports refused at a port: S1 and S2 flooding into link 1-2 after it
  failed at 17.2 s. The flood reaches S0 the other way.
- Already visible: Spotify's 12 s pause (egg 22), Amazon's 8 s on/off,
  link 1-2 going SILENT at 17.1 s (egg 21), and delay on S3->S4 (Steam's
  path) climbing from 0.55 ms to 20 ms as its queue fills.
- Every customer, and every receiver ("unknown"), shows one "other"
  packet of 0 bytes, once, at the start, to its own range: the
  announcement every app sends its own switch when it starts
  (`src/sim.rs`). It is each app's first new connection too.
- The scanner: host 10.44.73.250 (Amazon) opens 50 new connections, all in
  Spotify's peer's range, 8 / 13 / 12 / 13 / 4 a second from 12 s to 16 s
  (50 within 5 s). Every other host opens 1 or 2, all at 0 s.
- Acks track data one-for-one: Steam 48,751 sent and 48,723 acked; Spotify
  5,638 and 5,637.
- The scanner (egg 23) shows up as Amazon sending 50 unacked 60 B TCP
  packets from 12.4 s to 16.4 s. The log does not say where they went, so
  it cannot yet tell a scan from the near miss of many packets to a few
  addresses.

- Since TRAFFIC every second, DROPS and LINKS: **21,466 B** per truth
  run (truth build). The claim build logs 15.3 to 16.4 KB on the 30
  practice claim runs; egg 23's six on runs lose 4 to 11 writes at the
  end (1 to 15 before these records), after the egg, so `make check`
  still wins all three.

## Measured on the hidden map (practice run-c's apps, load 1.5)

`scripts/make-grid-world.py` moves run-c onto the SUBMITTING.md grid.
Logging switch S0, before and after one report per timer:

| | log | events lost: reports / keepalives | SILENT records |
|---|---|---|---|
| one report per record | 40,125 B | 5,543 / 3,458 | 565 |
| one report per timer | 55,932 B | 253 / 235 | 84 |

- Before, S8 went SILENT on all four ports at 1.3 s: its controller lost
  the keepalives behind report copies, not the links.
- After, every switch's TRAFFIC for all 39 seconds arrives (585 records).
- S6, S7 and S8 refuse our reports at queue 1 almost every second (300 to
  518 over the run); the flood gets them through another way.
- Keepalives are now most of the load, 40 punts/s on a degree-4 switch,
  and the 84 SILENTs left come from them.

### ROUTES and egress (logging switch S7, load 1.5)

Run-c on the grid, and egg 21 run 04 on the grid with the 64 KB cap
(link 1-2 fails at 16.2 s). The build before ROUTES, then this one:

| | run-c log | egg 21 log | ROUTES records |
|---|---|---|---|
| before | 54,070 B | 53,797 B | - |
| with ROUTES and egress | 56,690 B | 56,406 B | 65 / 55 |

- Every ROUTES cell matches the harness's default rule (shortest path,
  lowest neighbour id on a tie, fixed backup), the ground truth here
  since these worlds override no route: 190 of 207 on run-c, 208 of 210
  on egg 21. The rest are real:
  - the scanner's route from 12 s;
  - routes held from a failover second by customers that then went
    quiet (Spotify paused, Amazon off).
- The failover shows at the second it happens, on S1 and S2 (both ports,
  then the backup alone), and on the switches whose transit traffic it
  moves (S6, S7, S8), nowhere else.
- **When link 1-2 fails, the harness's backups make forwarding loops.**
  S2's backup toward S0 is S7. S7's shortest path to S0 ties between S2
  and S6, and the lower id sends it back to S2; S1 and S6 do the same.
  Fortnite's data, Amazon's data and Spotify's acks go round S2-S7 and
  S1-S6 until their TTL runs out or they are dropped. That fills both
  directions of both links at ~9.8 Mbit/s from 17 s, in every build.
  Spotify, which resumes at 25 s through S1-S6, gets almost nothing
  through. ROUTES shows the loop as a packet sent back out the switch
  port it came in on. **[claude]** The first build skipped those, taking
  them for an app's announcement to its own switch; the skip is now for
  a host port only.
- `print` rebuilds each link's load from ingress TRAFFIC, ROUTES and
  DROPS and checks it against LINKS: within 2% on 40 of the 44
  directed links. The four loop links are off by 28-38%, because the
  rebuild stops a path where it loops, while real packets go round
  until TTL or a drop. Overall error is 16% (run-c) and 23% (egg 21).
  Rebuilt delivery against egress cells: 0.4% and 2.6%.
- MINTTL (+1 KB, 88 records on run-c) shows the loops directly. From
  the 20 s window on, packets reach S1 from S6 and S7 from S2 with TTL
  0, and S6 and S2 with TTL 1: they go round until their 64 hops run
  out. Every normal path reads 57-63. The scanner's path along the
  bottom row (S10 S11 S12 S13 S14) shows in the 15 and 20 s windows only.
- Ingress counts are the same as before, packet for packet. Egress
  matches what each receiver got: Amazon's data leaves 50 packets more
  than its peer received, the 50 scanner packets Spotify's peer got.
- Egg behaviour is the same in both builds: Spotify's pause (14-24 s on
  run-c), Amazon's on/off, the scanner's 50 destinations in 5 s, link 1-2
  SILENT at both ends, drops, and the worst delay. All three detectors
  answer the same.

## Measured on truth run 1's world (`make truth-like`)

`worlds/truth-like/run1.toml` has run 1's 53 ranges, its 32-customer
contract and its plants. At load 1.0 its traffic is run 1's: 1.00x of its
data into the network and 1.14x on the links (`scripts/traffic-vs-run1.py`).
1.25 and 1.5 are scaled from that; **[user]** 2.0 and 3.0 are padding, so
nothing is tuned to the edge. Truth build, by host port, S7 logging;
unknown is cust 0 after `src/resolve.rs`:

| load | log | all but LATENCY | PORT_TRAFFIC | LATENCY windows, even / odd | unknown |
|---|---|---|---|---|---|
| run 1 (real, room for 15) | 64,509 B | 57,224 B | - | 16 / 0 of 19 | 1,546,077 B/s |
| 1.0 | 57,555 B | 39,433 B | 14,771 B | 19 / 20, all | 0 |
| 1.25 | 57,790 B | 39,668 B | 14,799 B | 19 / 20, all | 0 |
| 1.5 | 58,247 B | 40,102 B | 15,117 B | 19 / 20, all | 0 |
| 2.0 | 58,701 B | 40,492 B | 15,465 B | 19 / 20, all | 0 |
| 3.0 | 59,992 B | 41,783 B | 16,186 B | 19 / 20, all | 0 |

- No traffic is unknown at any load. Hosts outside the contract (the
  receivers, and senders in none of its ranges) show as their /24.
- Holding cells (above) halves PORT_TRAFFIC: 14.8 KB at 1.0, against
  27.7 KB when every cell went every second. Every LATENCY window now
  fits, with 5.5 KB to spare at 3.0. HOSTS costs ~1.2 KB.
- What a reader sees is still run 1's traffic: every customer's sum is
  1.00x run 1's, and a held customer's within 3%.
- Load hardly moves the log: all but LATENCY grows 2.4 KB from 1.0 to
  3.0. A cell is one (switch, second, port, class), and at 1.0 every one
  that will appear already does; more load makes the counts bigger, not
  the records longer.
- At every load: no write lost to the cap, no switch stopped, no event
  over the 4096 B input, the busiest switch (S7) using 54 of the 204
  traffic slots and 28 of the 64 route slots the timer test assumes, and
  the largest byte count 7.45% of a u24.
- Events lost to the 80/s budget: 397 at 1.0 and 298 at 3.0, against
  373 and 283 with room for 40. The difference is the reason-4 punts,
  about one per host port and one per 65,536 packets.
- Plants cut S5 off from 30.95 s to 36 s, and its TRAFFIC for 30-34 never
  arrives, as in run 1. At some loads one switch's second 0 or 3 is lost
  too (S2, S3, S4, S9); run 1 lost S12's 3 s and S10's 38 s. A report
  lost on the way, not to the cap; the build before holding lost the
  same seconds.

### With many customers

Run 1's world with N more customers, each a 0.05 Mbit/s app in its own
/24, at most 16 apps a switch (a scratch generator, not in the repo):

| customers | load | log lasts | PORT_TRAFFIC | LATENCY records | over the export budget | unknown |
|---|---|---|---|---|---|---|
| 72 | 1.0 | 40 s (25 s before holding) | 29,629 B | 138 | 24 | 0 |
| 72 | 1.5 | 40 s | 30,796 B | 139 | 25 | 0 |
| 132 | 1.0 | 33 s (14 s before holding) | 38,343 B | 0 | 162 | 0 |
| 132 | 1.5 | 31 s | 39,648 B | 0 | 181 | 0 |

- Every added customer is named, and none is unknown.
- 72 customers fit the run; LATENCY gives up its odd windows and more.
  At 132 the log fills before the end. These small apps jitter by more
  than a packet in 10%, so most of their seconds count as moves.
- Reports over the export budget: with 72 customers all at 1-2 s, the
  reports of second 0, when every port starts at once. With 132 also at
  11, 21 and 31 s, after each refresh. Without holding the counts were
  21 and 189.

## Reading it

`print` shows the customers, data kbit/s and packets sent / acks back per
second, new connections per customer per second and by source host (how
many destinations, in whose ranges, the most in any 5 s), then latency as a matrix (row: the switch that measured; column:
the neighbour that sent; worst p99 of any window, `*` if silent for a
window) and as p99 per second for every directed link. `--detail` adds
every port's count, p1, p50 and p99. Then capacity, bytes in per switch
port (mean, min and peak, against capacity), packets refused per port,
and the seconds whose TRAFFIC never arrived. With ROUTES:
- each customer's path per direction, and the second it changed (`|` a
  split, `loop`, `?` no route reported there);
- each link's load rebuilt from TRAFFIC, ROUTES and DROPS against LINKS,
  with keepalives (64 B times LATENCY's count) added to the rebuilt side;
- delivery per customer, rebuilt against the egress cells.

`--detail` adds every second of each.

## Using it on a truth run

```sh
cd examples/our_logger
cargo build --release --target wasm32-unknown-unknown --lib     # the switch.wasm
cargo run --release --bin print -- run.team --names customers.txt
```

On the practice network, `simlog_dump run.simlog | grep ' customer '`
stands in for `customers.txt`. `--names` takes any line holding a range
and a name, and the tool warns if a logged range has no name.

## The `traceroute` build: the claim for egg 30 (Mapper's TTL ladder)

Truth run 1 had Mapper (at S4) send 20 UDP packets a second of 64 B with
starting TTLs 1, 2, 3 ...: MINTTL read 0 at S4 from its host, at S3 from
S4, S2 from S3 and S7 from S2, every window. A forwarding loop after a
link failure also makes TTL-0 arrivals, but only on the looping pair's
switch ports. `examples/our_detectors/egg30_traceroute` reads it; `make
logger-traceroute` builds its switch.

- **[claude]** Log MINTTL only (one record kind; it was already in the
  truth build, so `print`, the decoder and `stress-check.py` know it).
  `traceroute` turns on `ttl` and keeps the 24 KB claim cap.
- **[claude]** Only rows at TTL 8 or under (`TRACE_LOW_TTL`), from every
  switch. An ordinary customer packet reads 63 at its own switch and one
  less a hop, and no grid path is 8 hops, so a quiet network sends
  nothing at all. Keeping the switch ports' low rows (not only host
  ports) costs ~7 B a second a port and shows the ladder's further rungs
  and any loop, so a log can be read by eye.
- **[claude]** S4 logs (`TRACE_LOGGER`): Mapper's own switch, so the row
  the detector needs never travels, and a grid corner with two links,
  so few report copies reach it.
- **[claude]** No new-pair punts and no CUSTOMERS record (`NO_PAIRS`, shared
  with `delay`): nothing reads them, and prefixes are dealt afresh every
  run, so the detector keys on the place, not the range.
- Real-network analogue: per-interface "TTL expired in transit" counters
  (ICMP Time Exceeded, `icmpOutTimeExcds`) and IP TTL histograms on edge
  interfaces, as sFlow/IPFIX collectors keep them.
- Measured: practice truth runs a, b and c moved onto the grid, at loads
  1.0, 1.25 and 1.5: **704 B**, 88 MINTTL records, every one a loop row
  (S1 port 2 at 0, S2 port 2 at 1, S6 port 0 at 1, S7 port 0 at 0, from
  18 s, after link 1-2 fails); the detector says false on all nine. No crash, S4
  named itself the logging switch in all nine, no write lost.
- Measured on `worlds/traceroute` (`make check-30`, 13 worlds at 3 loads):
  39 of 39 right. Logs are **393-2279 B**, so the 24 KB cap is never
  near. The largest is run05 (a ladder to S10 on top of the S0/S1/S5
  outage loops); run12 (another switch's ladder) is 2037 B. S4's host
  port is at TTL 8 or under in 39/39 windows on every positive, run03's
  ladder 16 at half rate included (its lowest per window is at most 7).
  It is 2/39 on run11 (the 1 s TTL-2 burst, across a window edge) and 0
  on every other negative.
- **[claude]** On those numbers the detector's `MIN_WINDOWS` went from 5
  to 15: 13 windows above the burst, 24 below every positive.

## The `ladder` build: the claim for egg 34 (a UDP sender's 0-7 ladder all run)

Egg 30's claim (C3: a TTL of 8 or under at S4's host port in 15 windows)
lost. **[user]** The egg is a UDP customer repeatedly sending TTLs 1, 2
... 8, 1, 2 ... 8: one sender stepping through every rung in order, not
any low TTL. MINTTL keeps only the lowest TTL a second, so it can't tell a
ladder from a constant low TTL, nor one sender's ladder from several
senders' TTLs. `examples/our_detectors/egg34_ladder` reads it; `make
logger-ladder` builds its switch, `make check-34` scores the pair on
`worlds/ladder`.

Claim 10 (`runs/submit/claim-egg34`) won **egg 7 · Traffic · The
traceroute** on Nov 4, 2026.

- **[claude]** One new record, HOST_TTLS (tag 27): each second, the UDP
  packets in on any host port of the switch at each TTL 0-7
  (`LADDER_RUNGS`), as the switch sees it (one taken), and how many of
  them were *steps*. All saturate at 255.
- **[claude]** A step is a packet at the TTL just above its sender's last
  one at TTL 0-7 (7 wraps to 0). Two stages (`src/ladder.rs`) find them in
  the data plane:
  - the first remembers each sender's last TTL in a register indexed by
    the low 12 bits of its address;
  - the second counts the packet at slot `ttl + 8 * step` of a 16-slot
    counter, whose change the controller reads each second.
  - The build is at the 8-stage cap.
- **[claude]** Per address, not per customer: claim builds name only the
  first 15 customers, and Mapper is not one of them. Packets the stages
  leave out (TCP, TTL 8 and up, the uplinks) don't break a sender's order.
- **[claude]** S4 logs (`TRACE_LOGGER`, shared with `traceroute`) and only
  S4 makes records: Mapper's own switch, so nothing travels and nothing
  is lost to a report drop. A second with no counted packet writes nothing.
- **[claude]** No new-pair punts and no CUSTOMERS record (`NO_PAIRS`).
  Prefixes are dealt afresh every run, so the detector keys on the place
  and the traffic's shape.
- Real-network analogue: NetFlow/IPFIX records keyed on source and TTL,
  or a traceroute-detection ACL on an edge port.
- Measured on `worlds/ladder` (`make check-34`, 23 worlds at 3 loads): 69
  of 69 right. Logs are **0-546 B** (39 rows of 14 B at most), so the 24
  KB cap is never near. Mapper's ladder puts 2-3 packets on every rung,
  19-30 a second at loads 1-1.5, and every packet after its first is a
  step. Per world, see `worlds/ladder/README.md`.
- On the first 19 worlds (57 runs), this claim's first version (any 4 of
  TTLs 0-7 lit, any protocol, no order) got 45: yes on ladders 5 and 7, on eight senders each at
  one TTL, and on Mapper's ladder over TCP.
- C3's submitted pair (`runs/submit/claim-egg30`) on those 57 runs: 30, yes on every near miss with TTLs under 8 at S4 (run02, run08-12,
  run16-18).
- `worlds/ladder-stress` (9 worlds, not graded): 13 of 27. It says no to
  the egg at a rate outside 12-80 packets a second on TTL 0-7 (a ladder
  12 or 16, or Mapper at ½ or 3× its rate, at some loads), with a second
  low-TTL sender at S4, or from two hosts in turn; and yes to a twin at
  S4 at Mapper's rate. Truth runs 1 and 2 show none of these.
- Practice truth runs a, b and c moved onto the grid, at loads 1.0, 1.25
  and 1.5: no crash, **0 B** (no low TTL at S4), false on all nine.
- `worlds/truth-like/run1.toml` (truth run 1 rebuilt) at the same loads:
  546 B, 39 of 39 ladder seconds, true on all three.
- Truth runs 1 and 2 were logged by the truth build, which has no
  HOST_TTLS, so the detector says false on them.

## The `linkfail` build: the claims for eggs 25 and 26 (links down together; link 1-6 flapping)

Truth run 1 had both ends of links 0-1 and 10-11 go SILENT at 21.9 s and
hear each other again at 30.0 / 30.1 s, as one event (egg 25), and both
ends of link 1-6 go SILENT for 1,702 ms four times, every 4 s from 5.9 s
(egg 26). `examples/our_detectors/egg25_two_links_down` and
`egg26_flap_1_6` read it; `make logger-linkfail` builds their switch.

- **[claude]** Log SILENT and HEARD for links 0-1, 10-11 and 1-6
  (`LINKFAIL_LINKS`), and DROPS for the ports facing them (below). Only
  their ends (S0, S1, S6, S10, S11) ever make such a record, so only they
  send. No keepalive counts (LATENCY): with a log this small nothing is
  cut, and a lost report is made up by sending again (below), not by a
  second kind of record.
- **[claude]** DROPS, once a second, for an end's ports toward a watched
  link (by the neighbour its keepalives name), customer packets only, and
  only a second that refused some. A link too full to carry keepalives
  goes SILENT at both ends just as a failed one does: world
  `worlds/linkfail/run18` congests 1-6 in four 1.7 s bursts and matches
  run05's real flap tick for tick. The drops tell them apart. Customer
  packets refused at each end toward the other, from the second before
  the silence to two after:

  | Worlds (loads 1.0 / 1.25 / 1.5) | at the SILENTs | most in any 4 s, any watched port |
  |---|---|---|
  | run01-07, 09-16 (every real 0-1, 10-11, 1-6 outage) | 0 at every end | 780 (S1 toward S6, run09 at 1.5: the backup routes around a failed 0-1) |
  | run18 (1-6 congested, never failed) | S1 3,680-3,926; S6 2,102-2,141 | 3,926 |
  | run19 (1-6 full both ways) | 0 | 618 (S6 toward S1, S5's outage rerouting) |
  | truth run 1 (all switches' DROPS) | 0 on every watched port | — |
  | practice truth a, b, c on the grid (link 1-2 fails) | — | 1,567 (S1 toward S6, the backup loop; S6 toward S1: 0) |

  A failed link refuses nearly nothing: the harness moves the routes off
  it. A silence is discounted only when **both** ends refused more than
  `MAX_DROPS` = 1,000: a link full both ways is what silences both ends,
  and it refused 2,102 or more at each end in run18. One way full (backup
  routes through S1 toward S6, up to 1,567 in 4 s on the practice worlds)
  silences only one end, so it must not hide a failure at the same time.
  No world shows both ends over 618 except run18. DROPS are not sent
  again: they are not needed twice. S1, the logging switch, is an end of
  0-1 and 1-6, so its own never cross a link; S6's cross 1-6, and if they
  were lost a congested 1-6 would count as failed. In run18 they arrived
  at every load. Largest log over the 57 world runs: 734 B
  (run18). Real-network analogue: ifOutDiscards (RFC 2863) beside the
  linkDown trap, which is how an NMS tells a congested interface from a
  dead one.
- **[claude]** Records are not sorted: a restated SILENT arrives after
  its HEARD (S0 for 0-1 in run01). Both detectors read SILENT `at_ms`
  and DROPS `sec`, never a record's place in the log
  (`log_views::links::both_ends_silent` sorts; `outages`, which reads by
  position, is used by neither).
- **[claude]** S1 logs: an end of 0-1 and of 1-6, one hop from S6 and two
  from S11, and already the logger of `delay`. Its controller takes ~30
  keepalives a second and the few report copies this build sends, far
  from the 80 a second that made S7 log false one-sided silences in
  run 1. Not S5: it reboots at 30.9-36 s in run 1.
- **[claude]** No new-pair punts and no CUSTOMERS record, as in `delay`:
  nothing reads them, and the controllers keep their events for
  keepalives.
- **[claude]** Every 2 s (`LINKFAIL_RESTATE_TICKS`) an end sends every
  SILENT and HEARD it has made again (the newest 64 at most), and the
  logging switch writes each distinct record once. S0 and S10 have two
  links each: when 0-1 (or 10-11) is down and S5 is too (S5 rebooted
  9 s after egg 25 in run 1; another seed may overlap them), they are cut
  off, and a report sent once is lost. Measured on a grid world with S5's
  three links down 21.0-33.0 s around egg 25: S0's and S10's SILENTs
  reached the log after the links came back, and egg 25's detector said
  yes. Detectors therefore read the records in any order, and once each.
  Real-network analogue: an SNMP linkDown trap, backed by the NMS
  polling ifOperStatus / ifLastChange, or a link-state database's
  periodic refresh.
- **[claude]** Measured on practice truth runs a, b and c moved to the
  grid (`scripts/make-grid-world.py`), loads 1.0 / 1.25 / 1.5: no crash,
  log 0 / 18 / 36 B. The records are one-sided S6-toward-S1 silences:
  link 1-2 fails there, and the harness's backup loop fills S1->S6, so
  S6 misses ten keepalives in a row. With egg 25 and egg 26's flap
  planted on that world at 1.5: 252 B.
- Egg 26 (`egg26_flap_1_6`) reads the same build: 1-6 down at both ends
  at least 3 times, each without both ends refusing more than 1,000
  customer packets toward each other (run18's congestion is not a
  flap). On the planted grid world above: yes (4 flaps, 252 B
  log); on the S5-partition world, the crash-check worlds and their
  one-sided S6-toward-S1 silences: no.

## The `portstats` build: the claim for eggs 28 and 29 (12-13 and 6-7)

Truth run 1 showed two eggs in the same counters. S12 -> S13 dropped
from ~9 to a flat 3.8-4.0 Mbit/s for 4 s in every 8, with S12's port
toward S13 refusing 62-405 packets a second only then (egg 28). S6's
port toward S7 refused 84 customer packets a second all run while the
link carried 1.6-2.1 of its 10 Mbit/s, unqueued (egg 29).
`examples/our_detectors/egg28_cap_12_13` and `egg29_lossy_6_7` read
them; `make logger-portstats` builds their one switch.

- **[claude]** One build for both eggs: they read the same records on
  two links. Each egg is still its own claim (one claim wins one egg),
  with this switch and its own detector.
- **[claude]** Log DROPS, LINKS and CAPACITY: a port's discards against
  the bytes the far end took in and the link's speed. Plus LATENCY: it
  is what names the neighbour a port faces (`log_views::capacity`), and
  egg 29's detector reads its keepalive worst p99 to tell an idle lossy
  hop behind a shallow queue from a link cut to a lower speed (whose
  full queue holds keepalives 80 ms) or a full default queue (33 ms).
- **[claude]** Only S6, S7, S12 and S13 make records (`PORTSTATS_LINKS`),
  and only about their port facing the other end of the watched link:
  one LINKS, DROPS and LATENCY row each. CAPACITY goes whole, since it
  is made at 0.2 s, maybe before a keepalive has named the port. A
  run's log is ~4.0-4.5 KB; a drop every second at all four ends would
  add ~2.3 KB.
- **[claude]** S12 logs: an end of 12-13, so S13's records travel one
  hop, S7's one and S6's two. Not S7, which in truth run 1 ran past its
  80 events a second and lost keepalives (FINDINGS.md); egg 29 reads
  S7's keepalives from S6.
- **[claude]** No new-pair punts and no CUSTOMERS record, as in `delay`.
- `portstats` turns on `links` but keeps the 24 KB cap.
- Real-network analogue: SNMP IF-MIB polling of two links' interfaces
  (ifOutDiscards, ifInOctets, ifSpeed), or RMON history samples, as an
  NMS graphs a link's utilisation beside its discards.

## The `traffic` build: the claims for eggs 31 (UDP flood at S2) and 32 (Login stops at S8)

Truth run 1 had untracked UDP entering at S2 jump from ~275 to ~2,275
pkt/s for 15 s (15-29 s), at ~79 B a packet against ~190 B; and the
second Login (10.11.92.0/24 at S8, untracked) send TCP at 25 pkt/s of
100 B, then stop for good at 18 s. Both show only in ingress TRAFFIC.
`examples/our_detectors/egg31_udp_flood_s2` and `egg32_login_stops` read
it; `make logger-traffic` builds the switch for both.

- **[user]** One feature for both eggs: ingress TRAFFIC per class, from
  S2 and S8 only (`TRAFFIC_SWITCHES`). Every other record and every
  other switch is dropped before it is sent (the same `retain` as
  `delay`).
- **[claude]** S3 logs (`TRAFFIC_LOGGER`): it is one hop from both S2
  and S8 on the grid, and quiet (no port above 0.62 Mbit/s in, truth
  run 1). S7, the default, is the busiest switch on the grid.
- **[user]** Login is counted by prefix, not by the lowest-15 rule.
  **[claude]** The second Login is not in the contract at all (the
  contract lists only apps with a preset, and 10.11.92.0/24 is missing
  from run 1's CUSTOMERS though it sorts 6th), so the program can't learn
  it: `TRAFFIC_PINNED` puts 10.11.92.0/24 ahead of the contract, as
  customer 1. It is a counter configured per customer prefix, as an
  operator would set up an ACL counter or a NetFlow/IPFIX aggregation
  for a prefix they care about.
  - **Risk:** practice claim runs deal ranges out afresh every run. If
    the hidden runs do, the pin counts nothing, and egg 32's detector
    falls back to S8's "unknown" bucket, where run 1 had Login (and no
    other sender at S8).
- **[claude]** The CUSTOMERS record is kept (80 B), so the egg 32
  detector finds the pinned range's customer number from the log.
- **[claude]** No new-connection punts (as `delay`): nothing reads
  PAIRS, and S2 (155 Home users hosts) would spend its event budget on
  them.
- Log: 1,555 B on practice truth runs a-c on the grid at 1.0-1.5
  (S2 and S8 hold few customers there). On worlds/traffic (run 1's
  background) 3,099 to 3,475 B; the biggest is run10 and run12 at 1.5,
  14% of the 24 KB cap. All 39 seconds of both switches arrive.
- Real-network analogue: per-interface, per-prefix ingress counters at
  the access switch (SNMP ifInUcastPkts by protocol, or IPFIX
  aggregated by source prefix), polled every second.


## Customer IDs and chronological deltas (2026-11-03)

This supersedes the host-port truth counters described above.

- **[user]** Encode the startup customer map and count by IP customer. Data
  uses its source IP; ACKs use their destination IP, so ingress data, received
  data and ACKs all refer to the original data sender. Use the contract's
  longest-prefix match. ID 0 means no matching range; IDs 1..255 index the
  emitted CUSTOMERS record. A larger contract is rejected instead of truncated.
- **[user]** IDs are a whole byte internally, in network reports and in the
  final log. No 6-bit packing and no gzip. Existing short byte-count encodings
  are unchanged.
- **[codex]** Truth counter arrays are sized to the actual contract. New-pair
  counts use one slot per customer instead of four. Claim builds retain their
  existing 15-customer selection. The byte ID space is not a guarantee that
  255 customers' snapshots fit the harness's 4096-byte timer input: fit depends
  on contract size, active slots, counter values and port-drop metadata.
- **[codex]** CUSTOMER_DELTA (tag 18) has the same byte layout as short TRAFFIC
  (tag 13), but holds cells between updates. Keep the prior 10% change rule,
  repeat changes the next second, and refresh every 10 seconds. A zero cell
  stops a counter; new-connection counts are never held. The map is written
  first by the logging switch. Claim TRAFFIC stays absolute, not held.
- **[codex]** Expand deltas per switch in timestamp order, stably within a
  second. Multiple chunks for a second share one carry-forward step. Preserve
  the original log positions. This prevents a late active report from
  overwriting a newer stop. Rust and Python readers implement this ordering.
- **[codex]** Legacy port logs remain readable and are explicitly labelled as
  host-based in `print`; sender-based reconstruction is disabled only for those
  old logs. New customer logs retain sender-based ACK and delivery analysis.
  Decode byte counts use the input cursor, not re-encoded record sizes.

Real-network analogue: ingress/egress IPFIX customer-prefix classification,
with a dictionary of customer IDs and periodic counter updates.

## Rate-limited low-TTL events (2026-11-03)

- **[user]** Truth builds record arrival milliseconds, switch, ingress port,
  TTL, source customer and destination customer. Both customers describe the
  actual IP endpoints, including ACKs. Unknown addresses use customer 0.
- **[user]** One minimum per switch resets to 59 each one-second interval.
  Only strictly lower TTLs qualify. One token replenishes per second, capped
  at five; the bucket starts full. An admitted event consumes a token and
  lowers the minimum. Rejected events do not lower it. Normal packets never
  raise it. Thus a reset and an event can happen on the same packet.
- **[codex]** TinyVM has no clock field or controller register-write action.
  A one-entry table publishes the controller interval. A register stage
  lazily resets/refills on the next packet, before punting. Interval boundaries
  follow installation of that table update and can lag simulated wall time
  by the configuration delay. Accumulated refill is capped at five.
- **[codex]** LOW_TTL_HOSTS, tag 22, is eleven bytes: tag, arrival_ms u16,
  switch u8, port u16, TTL u8, source (customer u8, host u8), destination
  (customer u8, host u8). Each endpoint is fixed at two bytes. A /24 uses
  the low IP byte; a /32 uses zero padding. Longest-prefix matching selects
  /32 exceptions inside /24 ranges. Customer 0 means unknown, encoded (0, 0).
  Other prefix lengths retain their customer ID with zero host but cannot
  reconstruct an exact IP; readers explicitly report IP unavailable. Legacy
  customer-only tag 21 is still decoded. Events are batched at the
  next controller timer. Arrival timestamps retain millisecond precision;
  events beyond u16 milliseconds are omitted (the assignment runs for 40 s).
  At most 44 event punts per switch fit the 40-second run (5 initial + 39
  refills); shared controller and report budgets can still drop observations.
- **[codex]** This replaces truth-build MINTTL polling; existing traceroute
  claim builds retain their legacy MINTTL format and behavior. Exact IPs are recoverable for /24 and /32 customers using the startup
  customer map; packet identity is not recorded, so matching events across
  switches remains ambiguous for simultaneous packets with the same endpoints.

## Sampled packet-size quintiles (2026-11-03)

- **[user]** Estimate per-customer ingress data packet-size quintiles every
  five seconds, retain whole-byte resolution, and record sample counts.
  ACKs, reports, keepalives and transit observations are excluded.
- **[codex]** SIZE_QUINTILES (tag 23): tag u8, switch u8, start_s u16,
  end_s u16, row count u8; each row is customer u8, samples u8, and five
  u16 sizes (p20, p40, p60, p80, p100). Quantiles use nearest rank. p100
  is the sample maximum, not a guaranteed maximum of all traffic.
  The original exact-byte format excluded sizes above 65535; the logarithmic
  format below retains those packets as overflow.
- **[codex]** The dataplane keeps one highest-priority packet per sample
  bucket, using a deterministic 16-bit feedback generator independent of
  packet size. Each customer has 8 buckets when the contract plus unknown
  has at most 40 entries, 4 through 56 entries, otherwise 2. The reduced
  capacity keeps the existing tested 63-customer counter snapshot envelope
  below 4096 bytes. This is a small approximate, stratified sample; it is
  not a statistical accuracy guarantee. Quiet customers produce no row.
- **[codex]** Samples are held in registers and exported through reserved
  C_BYTES counter slots, using wrapping deltas to replace a stored value.
  Each value includes its five-second epoch; old samples never count in a
  new window. No extra packet punts or controller events are needed.
  Source customer IDs use the existing longest-prefix map, with 0 unknown.
- **[codex]** The existing 4096 connection-hash flags are packed two per
  register, preserving the same collision behavior while making room for
  samples within the 4096-slot register-array limit. Pipeline tests execute
  the generated sampling instructions and check both flags in a slot.
- **[codex]** Windows are [0,5), [5,10), etc. The 40-second harness has no
  final timer at 40, so [35,39) is emitted explicitly as a partial window.
  Epoch changes are installed through the configuration pipe and boundaries
  can lag by that installation delay. Reports can still be lost in transit.
- **[codex]** Table lookup results now use a separate scratch metadata key:
  TinyVM writes the matching entry ID after executing its action. Sharing
  that key with the published epoch overwrote it and prevented the earlier
  low-TTL token bucket from refilling. A native VM regression test covers
  both epoch values after the actual table lookups. Table installs append
  rather than upsert, so epoch changes install a higher-priority entry first
  and then delete the previous entry. Tests cover repeated updates, skipped
  epochs, table capacity and uninterrupted lookups.

- **[user, 2026-11-04]** Use a window ID for quintile headers. Tag 24 has
  tag u8, switch u8, window u8, row count u8, followed by unchanged 12-byte
  rows. Windows 0..6 denote [5*w,5*w+5); window 7 denotes [35,39).
  Other intervals retain tag 23 with explicit endpoints. Readers accept
  both tags and normalize them to the same record type. All five quintiles
  are present even with fewer than five samples; the sample count remains
  explicit because repeated quantiles do not identify the sample count.

## Fixed logarithmic quartiles (2026-11-04)

This supersedes the emitted quintile rows; tags 23 and 24 remain readable.

- **[user]** Use logarithmic one-byte values and three quartile boundaries,
  retaining fixed-width records. Tag 25 has the four-byte header
  [tag, switch, window, row_count]. Each row is exactly five bytes:
  [customer, sample_count, p25_code, p50_code, p75_code]. Window IDs retain
  the mapping above, including the partial [35,39) window.
- **[codex]** Select nearest-rank p25/p50/p75 from the sampled sizes, then
  encode round(16 * log2(bytes)) + 1. Zero bytes has code 0; rounded steps
  requiring code 255 or above use overflow code 255. Codes 1..254 decode to
  2^((code-1)/16) bytes. The first overflowing integer size is 58,810 bytes.
  Non-overflow quantization error is below 2.2%, separately from sampling
  error. Print uses approximate sizes and an explicit >=58810 overflow.
- **[codex]** The dataplane saturates sample sizes at 65535 instead of
  discarding larger packets: they still participate in the quartile ranks
  and encode as overflow. This keeps all sample-counter storage bounded
  while supporting the simulator's wider packet-size field.
- **[codex]** Tests exhaust all u16 inputs for monotonicity, relative error,
  zero and overflow boundaries, plus fixed row width, quartile ranks,
  truncated records, and legacy decoding.

## Login application-stop claim (local egg 32)

- [user] Detect Login's outgoing application-data pause while inbound TCP and
  outgoing ACKs remain alive (truth run 2, S8, second 18 onward).
- [codex] `login` enables the existing local-endpoint address counter pipeline
  (`routes`), but logs only S8's address traffic and its dictionary. S8 writes
  locally; no other switch reports. No new-pair punts. No pinned prefix.
- [codex] Send active cells every second and explicit zeros when they stop;
  keep the standard local-traffic decoder and ten-second refresh semantics.
  This avoids deriving claim silence from the truth logger's 10% hold policy.
  The build retains the 24 KB limit. Source/destination and local ACK identity
  have the same meaning as the current truth logger.
- [codex] The detector requires five active seconds, then six terminal silent
  seconds with reverse data and ACKs. Baseline mean TCP sizes 60..200 bytes in
  both directions identify Login's small transactions at S8. These boundaries
  are provisional, tested against local controls; the hidden boundaries and
  egg name are unknown. Missing seconds break evidence. A periodic app with
  the same profile and a terminal long off phase is an unresolved lookalike.
- Real-network analogue: bidirectional per-endpoint IPFIX at an access switch,
  classifying TCP payload and ACK-only packets. Offered egress traffic alone
  does not prove delivery; continued locally generated ACKs corroborate life.

## The `delay1314` build: the claim for egg 27 (13-14 slow both ways)

Truth run 1 had keepalives on link 13-14 take 25.05 ms in both
directions, in every logged window, on a link carrying 0.42 Mbit/s one
way and nothing the other. `examples/our_detectors/egg27_slow_13_14`
reads it; `make logger-delay1314` builds its switch, `make check-27`
scores the pair on `worlds/slow1314`.

- **[claude]** `delay1314` turns on `delay` and moves it: `LOGGER` and
  `DELAY_SWITCHES` change with it, and every other `delay` choice (no
  CUSTOMERS, no new-pair punts, only LATENCY, LINKS and CAPACITY, the
  24 KB cap) is reused unchanged. Two `cfg!` arms on two constants,
  rather than a second copy of the record filter.
- **[claude]** Only S13 and S14 make records, as egg 24's two ends.
- **[claude]** S14 logs, not S13: S14 has two switch ports and no hosts,
  S13 three and three hosts (`S13 p1<-S12` peaked at 95% in truth run 1).
  The quieter end spends its 80 events a second on keepalives, not
  punts. S13's reports travel one hop.
- Log: 3,747 B on the practice truth worlds moved to the grid, at every
  load (78 LATENCY, 78 LINKS, 2 CAPACITY records): all 39 windows of
  both ends, far under 24 KB.
- Detector rule, in its header:
  - **[user]** Calm windows only (under ~80% of capacity both ways);
    median p1 each way; both above a floor; slow / fast under ~2-3x.
  - **[claude]** Floor 5 ms, ratio 2x (egg 24 says yes above 3x, so the
    two never both say yes), 80% calm, 3 windows at least.
- Real-network analogue: OWAMP (RFC 4656) / TWAMP (RFC 5357) one-way
  delay between PTP-synced routers, against ifInOctets / ifSpeed, as an
  SLA monitor flags a link whose delay is out of line with its length.
- `make check-27` on `worlds/slow1314` (12 worlds x 3 loads): 36 of 36
  right. The log is 3,759 B in every world at load 1.5, run10's
  saturated link included.
