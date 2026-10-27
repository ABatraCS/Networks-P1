# our_logger: design

A wide logger for truth runs. Before we know what the eggs are, it records
what each customer sends every second, how delayed every link is, and when
a link goes quiet. `src/bin/print.rs` turns the log back into tables.
Decisions are tagged **[user]** (the team chose) or **[claude]** (chosen
while building; change freely).

## What is measured

| What | Where | How | Real-network analogue |
|---|---|---|---|
| Packets and bytes per customer per class (TCP / UDP / other / ack) per second | data plane at the switch a packet enters | LPM on `ip_src` (an ack: `ip_dst`) + counters | sFlow/IPFIX edge counters |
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
- **[claude]** At most 15 customers, the 16th block being "unknown". Any
  more count as unknown, and the CUSTOMERS record lists only the first 15.
- **[user]** Latency is summarised per 1 s window (was 5 s; `WINDOW_NS`).
  A port hears about 10 keepalives a second, so p1 and p99 are close to
  that second's minimum and maximum. Windows end at 1, 2 ... **39 s**,
  not 40: no timer fires at the run's end, and
  reports need time to reach the log. `RUN_NS = 40 s` comes from the
  handout. Each row carries `n`, the keepalives heard. A full link loses
  keepalives, so its percentiles describe only the ones that got through,
  and `n = 0` with a neighbour we know means the link was silent all
  window.
- **[claude]** Traffic is labelled with the second that just ended. The
  last second (39 to 40 s) is never written.
- **[claude]** The timer aims at the next 100 ms mark rather than adding
  100 ms. An action lands `control_delay` (2 ms) after the call, so a plain
  100 ms timer runs at 102 ms, and one second in five held nine ticks: a
  10% dip every 5 s.

## Reports and the log

- **[user]** Reports flood to the logging switch (S0), with origin/seq
  dedup, as in `broken_link`. Floods skip host ports.
- **[claude]** The logging switch writes the CUSTOMERS record (every
  range, in index order) on its second timer, once the log is surely its
  own. That makes the log self-describing, so a truth log can be joined
  to the server's `customers.txt` by range.
- The format is in the `src/log/record.rs` header. Records are led by
  their tag and have variable length. `Record::decode` stops at an
  unknown tag or a record cut short.

## Measured on the practice truth runs (loads 1.0 / 1.25 / 1.5)

- Log: **16,038 B** in every run (431 records: 184 traffic, 234 latency,
  10 pairs, 2 link, 1 customers), on 6 switches and 6 senders; latency is ~9.4 KB of
  it. At the hidden network's likely ceiling (15 switches, ~15 senders,
  ~40 directed ports) it scales to about 13 KB of traffic plus 29 KB of
  latency, ~42 KB. That fits the practice truth cap (64 KB; the hidden
  truth cap is not published yet) but is far over a **16 KB claim**: a
  claim build must cut it down to what its detector reads.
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

## Reading it

`print` shows the customers, data kbit/s and packets sent / acks back per
second, new connections per customer per second and by source host (how
many destinations, in whose ranges, the most in any 5 s), then latency as a matrix (row: the switch that measured; column:
the neighbour that sent; worst p99 of any window, `*` if silent for a
window) and as p99 per second for every directed link. `--detail` adds
every port's count, p1, p50 and p99.

## Using it on a truth run

```sh
cd examples/our_logger
cargo build --release --target wasm32-unknown-unknown --lib     # the switch.wasm
cargo run --release --bin print -- run.team --names customers.txt
```

On the practice network, `simlog_dump run.simlog | grep ' customer '`
stands in for `customers.txt`. `--names` takes any line holding a range
and a name, and the tool warns if a logged range has no name.
