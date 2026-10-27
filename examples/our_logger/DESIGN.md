# our_logger: design

A wide logger for truth runs. Before we know what the eggs are, it records
what each customer sends every second, how delayed every link is, and when
a link goes quiet. `src/bin/print.rs` turns the log back into tables.
Decisions are tagged **[user]** (the team chose) or **[claude]** (chosen
while building; change freely).

## What is measured

| What | Where | How | Real-network analogue |
|---|---|---|---|
| Packets and bytes per customer per class (TCP / UDP / other) per second | data plane at the source switch | LPM on `ip_src` + counters | sFlow/IPFIX edge counters |
| One-way delay per port, p1/p50/p99 per 5 s | controller | punted harness keepalives, `arrived_ns - sent_ns` | BFD/TWAMP probes |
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
  16 x 3 = 48 slots per array, under 1 KB even with every slot full.
- **[claude]** At most 15 customers, the 16th block being "unknown". Any
  more count as unknown, and the CUSTOMERS record lists only the first 15.
- **[user]** Latency is summarised per 5 s window. Windows end at 5, 10 ...
  35 s and then at **39 s**, not 40: no timer fires at the run's end, and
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
- The format is in the `lib.rs` header. Records are led by their tag and
  have variable length. `Record::decode` stops at an unknown tag or a
  record cut short.

## Measured on the practice truth runs (loads 1.0 / 1.25 / 1.5)

- Log: **5,858 B** in every run (235 records: 184 traffic, 48 latency, 2
  link, 1 customers), on 6 switches and 6 senders. At the hidden network's
  likely ceiling (15 switches, ~15 senders, ~40 directed ports) it scales
  to about 13 KB of traffic plus 5 KB of latency, ~18 KB. That fits a truth
  run's cap but **not a 16 KB claim**: a claim build must cut it down to
  what its detector reads.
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
- Every customer shows one "other" packet of 0 bytes, once. Not yet
  explained.

## Using it on a truth run

```sh
cd examples/our_logger
cargo build --release --target wasm32-unknown-unknown --lib     # the switch.wasm
cargo run --release --bin print -- run.team --names customers.txt
```

On the practice network, `simlog_dump run.simlog | grep ' customer '`
stands in for `customers.txt`. `--names` takes any line holding a range
and a name, and the tool warns if a logged range has no name.
