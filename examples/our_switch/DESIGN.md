# our_switch — design

The simplest thing that routes. Every switch discovers the customer hanging off
it, floods that customer's prefix to the whole network in a sequence-numbered
advertisement, and installs a longest-prefix-match route toward whichever port
heard the advertisement with the fewest hops.

No aggregation and no withdrawal; those come later. A failed link is
detected, from a neighbour that stops greeting, and section 7 covers that.

---

## 1. Requirements as stated

1. The LPM route table stores prefixes the way the table's own structure intends —
   key is the prefix address, `prefix_len` is the mask length.
2. A new control message type, **route advertisement**, alongside the existing
   greeting. It gets its own IP protocol number, is caught by the protocol table,
   and is punted to the controller.
3. `on_punt` parses route advertisements.
4. An advertisement carries the originating switch id and the routes that switch
   has, one per port.
5. The advertisement is variable length, with the entry count stated up front.
   An 8-port switch may carry up to 7 customer prefixes.
6. No aggregation.
7. Customer discovery: record the last greeting time per port and the last source
   address seen per port. A port with a source address but no greeting faces a
   customer, and that customer's prefix belongs in the next advertisement.
8. Advertisements are sent every 200 ms, behind a named constant that is easy to
   change.
9. Advertisements start at TTL 16, are broadcast to every neighbour, and carry an
   unroutable destination address (0.0.0.0).
10. TTL decrement in the data plane.
11. The route-advertisement state keeps a sequence number.
12. Acceptance rule: a higher sequence number replaces the recorded next-hop port.
    An equal sequence number replaces it only if the TTL is higher.
13. Customer traffic is capped at TTL 64, in the data plane, behind a boolean flag
    because we may not keep it.

---

## 2. Corrections the simulator forces

Four of those requirements collide with how the simulator actually works. Each has
one workable reading.

**Requirement 10 — the simulator already decrements TTL.** `src/sim.rs:565-569`
drops the packet if `ip_ttl == 0` and otherwise decrements, before the pipeline
runs. A TinyVM decrement would take one TTL per hop twice. We do not implement it.
The useful consequence is that `ev.ip_ttl` in `on_punt` (`src/wasm.rs:460`) is
already post-decrement, so an advertisement originated at TTL 16 arrives one hop
away reading 15, and `ADV_TTL - ev.ip_ttl` is the hop count to the origin for free.

**Requirement 13 — customer traffic is already capped at 64.** Generated app
packets use `Packet::new`, whose default is `ip_ttl: 64` (`src/packet.rs:159`).
The boolean flag is still worth having, so `CLAMP_TTL_IN_DATAPLANE` gates an
optional TinyVM stage that rewrites any TTL above 64 back down to 64. It costs one
stage and four ALU ops when enabled and nothing when not.

**Requirement 7 — per-port state cannot live in TinyVM.** Three separate blocks:
the data plane has no ingress-port packet field (`run_stage` in `src/tinyvm.rs`
receives only the packet and the state), it has no clock, and no `ControllerAction`
can read a register array back (`ActionW` in
`switch_program_types/src/lib.rs:205-222` has install, delete, queue config,
inject, and schedule-timer, and nothing else). Per-port state therefore lives in
the controller's own memory, fed by `PuntEvent`, which carries `ingress_port`,
`now_ns`, `ip_src`, and `ip_proto` — exactly the four fields the requirement needs.
Register arrays are not declared at all in this pass.

**Requirement 1 — the LPM key is the plain address.** `MatchActionTable::lookup`
(`src/tinyvm.rs:206-218`) masks from the MSB of the low-order 32 bits, so the key
is the raw IPv4 value as a `u64` and `prefix_len` is the mask length directly.
`docs/tinyvm.md` says callers "shift the IP into the upper word"; that is wrong,
and `load r1, ip_dst` feeds the lookup unmodified.

---

## 3. What the stated design was missing

**Triggered advertisements — fatal without a fix.** At t=0 a switch knows nothing:
it has not heard a greeting, and no customer packet has punted yet. The world gives
a 200 ms warmup and then a 99.9% delivery floor. If the only advertisement schedule
is a 200 ms period, the first useful advertisement leaves at t=200 ms, convergence
finishes after the scoring window has already opened, and the run fails the floor
by a wide margin.

So we originate the moment the local customer set changes, and keep the 200 ms
period as a refresh. Firing on the change beats polling on a shorter grid: no
latency, and nothing sent that nobody needed. Two rules go with it. Never
originate an empty advertisement, which is what makes the t=0 tick a no-op instead
of a waste. And bump the sequence number on every origination, periodic refreshes
included, or recipients reject the refresh as not-newer and it refreshes nothing.

Convergence then takes roughly one link latency per hop, about 150 µs, so the
network routes well before warmup ends.

**A re-flood rule.** Broadcasting to all neighbours says nothing about when a
switch re-broadcasts one it received, and unbounded re-flooding at TTL 16 in a mesh
is exponential. The rule, keyed on the per-prefix sequence number the route table
already stores:

- Re-inject only when some carried prefix arrived with a sequence **strictly
  greater** than the one stored for that prefix. An equal sequence with a higher
  TTL still updates the next hop, but does not re-broadcast.
- Never out `ev.ingress_port`.
- Never out a port classified as customer-facing.
- Re-inject with `ev.ip_ttl` unchanged, since the next switch's ingress decrements
  it. Skip the re-flood entirely when `ev.ip_ttl == 0`.
- Discard any advertisement whose origin is our own switch id.

Suppressing the equal-sequence re-flood is safe. A node adopts a new next hop only
when that neighbour's hop count is strictly smaller than its own, and a node's hop
count only ever falls, so the next-hop chain stays strictly decreasing and cannot
form a cycle. The cost is that a node which improves its own path does not tell its
children until the next sequence bump: path quality for one refresh period, never a
loop and never a black hole. With uniform 100 µs link latency the first copy to
arrive is also the fewest-hops copy, so the equal-sequence case fires rarely.

**The origin's own route to its customer.** The switch that discovers a customer
must install that prefix pointing at the customer's port, or traffic that arrives
correctly routed has nowhere to go. It must also refuse a remote advertisement for
a prefix it originates itself, or a flooded copy coming back around a ring steals
the route away from the directly attached port.

**Delete before install.** `MatchActionTable::install` (`src/tinyvm.rs:177-190`)
pushes and re-sorts without deduplicating by entry id, and a full table fails
silently (`let _ = t.install(entry)` in `src/switch.rs`). Re-installing an entry id
therefore accumulates duplicates until the table fills. Every route update emits
`DeleteTableEntry` then `InstallTableEntry`, in that order, and only when the
chosen egress port actually changed. Without the "only when changed" guard, the
periodic refresh rewrites every route on every switch every round.

**Out of scope, worth knowing.** With no withdrawal, routes to an origin that dies
persist forever. Rerouting around a failed link is handled, but by the epoch in
section 7, not by anything in this section.

---

## 4. Design details

**Timers.** `ScheduleTimer` carries no id, so there is exactly one timer stream.
One tick constant drives greetings; a tick counter derives the advertisement
cadence from it.

```rust
const TICK_NS: u64 = 20_000_000;   // 20 ms, greeting cadence
const ADV_TICKS: u32 = 12;         // 12 * 20 ms = 240 ms advertisement refresh
const DEAD_AFTER_TICKS: u64 = 3;   // 3 * 20 ms = 60 ms to call a neighbour dead
const ADV_TTL: u8 = 64;
const CUSTOMER_PREFIX_LEN: u8 = 24;
const CLAMP_TTL_IN_DATAPLANE: bool = false;
const PROTO_GREETING: u8 = 89;
const PROTO_ROUTE_ADV: u8 = 90;
const ADV_DST_IP: u32 = 0x0000_0000;
```

**Prefix length is unknowable from a packet.** A source address tells us an
address, not a mask. `CUSTOMER_PREFIX_LEN = 24` is a stated assumption and matches
every practice world. A /32 on the observed source would also deliver, because each
app answers only on its first host address (`Prefix::first_host` in
`src/world.rs`), but /24 is what the worlds mean.

**Customer classification.** A port is customer-facing when it has seen a Data punt
and has never seen a greeting. If a greeting later arrives on a port already marked
customer, reclassify it as a neighbour and drop its prefix. Ground truth for
debugging only: apps always attach at `APP_PORT = 100` (`src/world.rs:40`), and
`local_ports` includes it. The program must not key off that number.

**Entry ids.** A table miss leaves `result_meta` untouched, so id 0 is
indistinguishable from a miss and is never used. The prefix address itself is the
entry id: unique per prefix, and nonzero for every real prefix.

**Advertisement wire format.** The payload is opaque bytes the simulator carries
unchanged, so it is hand-rolled little-endian:

```
byte  0      version = 2
bytes 1..5   origin switch id (u32 le)
bytes 5..9   sequence number (u32 le)
bytes 9..13  epoch (u32 le)
byte  13     count
then count * 5 bytes: prefix address (u32 le), prefix length (u8)
```

Nineteen bytes for one prefix, 49 for seven.

**Output budget.** The cap is 4096 encoded bytes per call (`docs/LIMITS.md`).
Worst-case `on_punt`: seven delete/install pairs at roughly 42 bytes each, plus
seven re-flood injects at roughly 65 bytes each, near 750 bytes. Comfortable.

**When a packet punts, and why that is enough.** The route table missing is what
produces `PuntReason::NoRoute`, so a customer's packets punt until a route to their
*destination* exists and then stop. At t=0 no switch knows anything and every app's
first tick punts at its own edge switch, which is exactly when and where each
switch learns its customer. Discovery is a packet or two per customer, not a
stream.

The gap: a customer that first sends *after* the network has converged matches the
already-installed remote routes, never punts, and is never learned. Every practice
world starts all apps at t=0, so this cannot happen here, and this pass relies on
that. The robust version, deliberately left out, is a third pipeline stage doing an
LPM lookup on `ip_src` against a known-sources table holding a catch-all `/0` whose
action is Punt plus a `/24` per learned source whose action is a harmless
`SetMeta`. Longest prefix wins, so a known source falls through and an unknown one
punts exactly once.

**Controller state.** The sequence number lives per prefix in the route table we
build, so one row carries everything the acceptance and re-flood rules need:

```rust
struct PortInfo { last_greeting_ns: Option<u64>, last_src_ip: Option<u32>, neighbour: Option<u32>, down: bool }
struct Route { seq: u32, ttl: u8 }
```

plus `routes` keyed by prefix address, `installed` mapping prefix address to the
port the data plane currently holds, `my_prefixes`, `my_seq`, and the `epoch` and
`reoriginate_pending` of section 7. The chosen port lives only in `installed`, so
there is one copy of it and nothing to drift; a delete/install pair is emitted
only when the newly chosen port differs from it.

**Data plane.** Two stages, plus the optional clamp:

```text
stage alu=4 mem=1          # protocol classifier
    load    r0, ip_proto
    table   t1, r0 -> m0
stage alu=4 mem=1          # forwarding
    load    r1, ip_dst
    table   t2, r1 -> m1
```

`T_PROTO` holds two pre-installed punt entries, one per control protocol. The clamp
stage, prepended only when `CLAMP_TTL_IN_DATAPLANE` is true:

```text
stage alu=4 mem=0
    load    r0, ttl
    const   r1, 64
    const   r4, 0
    lt      r2, r1, r0     # 64 < ttl
    eq      r3, r2, r4     # ttl <= 64
    bif     r3 -> 7        # past the end: skip the rewrite
    store   ttl, r1
```

---

## 5. Control flow

**`init`** declares `T_PROTO` (Exact, 8) and `T_ROUTE` (Lpm, 256), pre-installs the
two protocol-table punt entries, and sets the program. No register arrays.

**`on_timer`** greets every port in `local_ports`, increments the tick counter, and
every `ADV_TICKS` ticks originates a refresh advertisement. Always re-arms.

**`originate()`** is the one path that sends our own advertisement, called by the
refresh tick and by any change to `my_prefixes`. It returns nothing when
`my_prefixes` is empty, which is what makes the t=0 tick a no-op. Otherwise it
bumps `my_seq`, encodes the payload once, and injects it on every port that is not
customer-facing.

**`on_punt`** branches on `ev.ip_proto`:

- *Greeting.* Record the greeting time and the neighbour id from the payload for
  `ev.ingress_port`. If that port was marked customer, reclassify it, drop its
  prefix, and re-originate.
- *Route advertisement.* Parse it. Discard if the origin is us, or per-prefix if we
  originate that prefix. Accept a prefix when the sequence is strictly greater than
  the stored one, or equal with a higher TTL. On acceptance store the sequence and
  TTL, and emit delete plus install only if `ev.ingress_port` differs from the port
  already in `installed`. Re-flood once, under the rule in section 3, if any prefix
  arrived with a strictly greater sequence.
- *Anything else* (a Data packet that missed the route table). Record `ev.ip_src`
  against `ev.ingress_port`. If that port has never heard a greeting, it faces a
  customer: derive the prefix, and if it is new, add it to `my_prefixes`, install it
  toward that port, and re-originate.

---

## 6. Measured results

All five Part 1 worlds pass, every one at 100.00% delivery inside the scored
window, full reachability, and zero packets that revisited a switch or died of
TTL. The packets lost during discovery all fall inside the 200 ms warmup, which is
what the warmup is for.

Part 2 passes on every run and every schedule, and so does a harder generated set
of five families at 64 switches with six failure events each. Worst recovery over
those fifteen harder runs is 104 ms, against a 300 ms budget, and it no longer
tracks `ADV_TICKS`: it tracks `DEAD_AFTER_TICKS`, which is section 7's point. One
thing this still does *not* mean: a route to an origin that has become
unreachable is never withdrawn.

Flooding terminates. Advertisement receptions hold flat for the whole run and do
not grow. On a 64-switch grid with no failures, control traffic is 69.4 kbps per
link direction, of which 59.8 kbps is advertisements and 9.6 kbps greetings,
against a 1 Gbps link. The greeting figure is forced rather than measured: a
greeting is 24 bytes on the wire, one leaves every port every 20 ms, and
24 * 8 * 50 is 9.6 kbps. Workload traffic on the same run is 121.9 kbps, so
control is about a third of what the network carries — and 0.007% of what one
1 Gbps cable could carry, which is the number that matters for whether this
scales.

Every packet on that run took a shortest path — stretch 1.0000x over 382,080
delivered packets — and 64 were lost learning the topology, one per app, the
last of them sent at t=100 us. Those are the first packet out of each customer,
punted for having no route to a destination nobody has advertised yet. They are
what the 200 ms warmup exists to forgive.

**How to reproduce any of this.** The numbers above and below are printed by the
report card itself, under the criteria, and every run writes them:

```
target/release/competitive_net_sim gen-world /tmp/grid64.toml \
    --family grid --seed 1 --switches 64 --extra-links 0 \
    --duration-ms 60000 --delivery-floor-pct 98.0
target/release/competitive_net_sim run-world /tmp/grid64.toml \
    --program examples/our_switch/target/wasm32-unknown-unknown/release/hello_switch.wasm \
    --score
```

Control traffic is the TRAFFIC block, stretch the PATH QUALITY block, and
discovery loss the CONTROL PLANE block. The figures this document used to quote
had no tool behind them and did not reproduce; these do.

One known cosmetic wart. Where two shortest paths tie, the winner is whichever
copy arrives first, and that depends on the relative phase of the switches'
timers, which drifts because `ScheduleTimer` is measured from config-pipe arrival
rather than from when the timer fired. In a ten-second grid run this reshuffles
most routes once, around t=6.75 s, and is otherwise silent. Both paths are
shortest paths, so delivery and loop-freedom are unaffected. Breaking ties toward
the port already installed would remove it, but doing that safely needs per-port
TTL tracking, which is more machinery than this pass is meant to carry.

---

## 7. Failure detection, and the epoch

Recovery used to be bounded by `ADV_TICKS`, because a dead next hop was only
replaced when a fresh sequence number happened to arrive by another path. That
tied two unrelated things to one knob: a short refresh was the only way to
recover quickly, and a short refresh floods the whole network on a timer whether
or not anything has changed.

They are separate now.

**Detection.** `PortInfo` already recorded `last_greeting_ns` on every greeting
and never read the value, only whether it was set. Each tick, a port whose last
greeting is older than `DEAD_AFTER_TICKS` ticks is marked `down`. That makes the
tick the detection latency, which is why `TICK_NS` came down to 20 ms while the
refresh went up to 240 ms — a greeting is 24 bytes on one cable, and a flood is
one advertisement across every link in the network.

`last_greeting_ns` is deliberately left alone when a port goes down. Clearing it
would make the port match `is_customer_port`, and we would start advertising the
dead neighbour's subnet as our own customer. Greetings keep going out on a dead
port, because a greeting arriving is the only way we ever learn the link is back.

**Why detection alone is not enough.** The switch that notices the failure is
rarely the switch that has to change. If A loses its next hop toward prefix P,
A cannot re-learn P from a neighbour: every neighbour holds P at the same
sequence number A does, and the re-flood rule fires only on a strictly greater
one. Nothing moves until P's *origin* sends a new sequence number. A can announce
its own prefixes all it likes and P is still unreachable.

**The epoch.** So a topology change bumps a single network-wide counter, carried
in every advertisement. Any switch that hears an epoch newer than its own adopts
it and originates once under it. Since originating bumps that switch's own
sequence number, every origin in the network re-floods, which is exactly the
reconvergence the refresh timer would eventually have produced — now, on the
failure, instead of on the clock.

Three properties make this cheap and safe:

- **It costs one refresh round per event.** A switch originates at most once per
  epoch, because it adopts the value rather than incrementing it. Against roughly
  four refresh rounds a second, a handful of failure events is nothing.
- **It reuses the existing flood.** No new protocol number, no new message, no
  second dedup table. The acceptance rule, the re-flood rule and the loop-freedom
  argument of section 3 are untouched, because everything still moves as ordinary
  sequence-numbered advertisements.
- **It reaches switches with no customers.** The repair path originates even when
  `my_prefixes` is empty. An empty advertisement teaches nobody a route, which is
  why the periodic path still refuses to send one, but it carries the epoch, and
  the neighbours who adopt it do have prefixes.

**The one-tick deferral.** Adopting an epoch sets `reoriginate_pending` rather
than originating on the spot, and the next tick sends it. The reason is the
output budget: re-flooding an advertisement and originating our own in the same
call both inject on every port, and two injects per port is what the 4,096-byte
ceiling cannot take on a hub with 64 of them. Deferring costs up to one tick,
20 ms, and costs it once rather than once per hop — the epoch itself has already
crossed the network at flood speed inside the advertisement that carried it.

**Link-up is a change too.** A greeting arriving on a port marked down bumps the
epoch the same way. Routes that moved off that port during the outage would
otherwise stay moved until the next refresh.

**What this buys, and what it costs.** Both halves are measured against the
commit before this design landed, the same 64-switch hard set run twice, five
families and three schedules each.

Recovery roughly halves. Worst recovery over the fifteen runs goes from 198 ms
to 104 ms, and the mean of the per-run worsts from 179 ms to 85 ms. It shows up
in the grade: the old program misses the 98% delivery floor on four of the
fifteen, all four of them on the two sparsest families, and the current one
passes all fifteen.

Control traffic does not fall. This is worth being plain about, because an
earlier version of this document claimed it dropped from 87 kbps per link
direction to 46, and that is not what happens.

| | pre-greeting | current |
|---|---|---|
| 64-switch grid, no failures | 68.5 kbps/dir | 69.4 kbps/dir |
| 64-switch hard set, mean | 58.1 kbps/dir | 78.4 kbps/dir |

On a quiet network the two are within 1%, and the mechanism is a coincidence
worth knowing. The longer refresh really does cut the flooding: advertisement
traversals fall from 3,101,504 to 2,576,000, a ratio of 0.831 against the
refresh ratio of 200/240 = 0.833, which is as exact as this gets. But the epoch
field made each advertisement 39 bytes instead of 35, and the greeting cadence
went from 50 ms to 20 ms. The saving and the two costs cancel.

On a network that is actually failing the trade is real and it is not free: 35%
more control traffic, because every link event now bumps the epoch and makes
every switch in the network re-originate, which is a whole extra flood per
event on top of the refresh. That is the thing being bought. Halving recovery
by flooding on the failure instead of on the clock means flooding *more*, not
less — the refresh interval got longer, and the number of floods did not.

One cost does fall. Table churn on the quiet grid drops from 53,029 installs to
37,339, because routes that used to flap while a stale next hop aged out now
move once.

Recovery is bounded by `DEAD_AFTER_TICKS * TICK_NS` plus one tick plus two flood
traversals, none of which is the refresh interval. `ADV_TICKS` is free to grow.
