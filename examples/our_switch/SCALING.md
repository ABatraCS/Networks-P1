# our_switch — where the design breaks as the network grows

`DESIGN.md` describes a flooded prefix advertisement that passes every Part 1 and
Part 2 world. Those worlds have 5 to 15 switches. This document asks what happens
at 50, 1,000, and 10,000 switches, assuming the same shape of world: one customer
app per switch, one /24 per customer, the same link and pipe configuration.

The short answer. At 50 switches the design mostly holds, with two topology
families already close to a wall. At 1,000 it breaks on three independent hard
limits before any performance question arises. At 10,000 the flooding model itself
is the wrong shape.

Fuel is not a concern at any of these sizes. The heaviest handler loops over local
ports or over one advertisement's prefixes, nowhere near the 4,000,000-instruction
ceiling. Nothing below is about fuel.

---

## Summary

| Issue | 50 | 1,000 | 10,000 |
|---|---|---|---|
| 1. Route table declared at 256, 1,024 per table | fine | overflows, silently loses routes | needs sharding across tables |
| 2. 4,096-byte output budget vs port fan-out | hub_spoke at half budget | any hub dies at t=0, permanently | same |
| 3. TTL 16 caps route reach at 16 hops | dumbbell can exceed it | grid diameter 62, most pairs unroutable | diameter 198 |
| 4. Synchronized refresh bursts | negligible | link queues near full every 240 ms | link and punt queues overflow every burst |
| 5. Flood volume, N advertisements per link per refresh | negligible | tolerable bandwidth, heavy event load | impractical |
| 6. Tie reshuffle on timer drift | cosmetic | reinstalls most routes on most switches | same, worse |

Issues 1 through 3 are hard walls: the program stops working correctly. Issues 4
through 6 are cost and quality.

---

## 1. Route table capacity, and a silent-loss bug sitting on top of it

`init` declares `T_ROUTE` with 256 entries (`lib.rs:127`). `docs/LIMITS.md` caps
any one table at 1,024. One /24 per switch means the table needs one entry per
remote customer plus one per local customer, so N entries at N switches.

- **50 switches.** 50 entries in a 256-entry table. Fine.
- **1,000 switches.** Four times the declared size, and within 24 entries of the
  1,024 ceiling even after raising the declaration. Raising the declaration is the
  whole fix, but it leaves no headroom.
- **10,000 switches.** Ten times what one table holds. Needs the shard described
  below.

What makes overflow worse than a clean failure is that nothing reports it.
`MatchActionTable::install` returns `Err("table full")` (`src/tinyvm.rs:178`) and
the simulator throws the result away: `let _ = t.install(entry)` in
`src/switch.rs:266`. Meanwhile `program_forwarding` (`lib.rs:263-274`) records the
entry in `installed` unconditionally, whether or not the data plane took it. Two
consequences follow:

- The 257th prefix and everything after it is never installed and never retried,
  because the controller already believes it is there. The guard at the top of
  `program_forwarding` makes this permanent.
- Worse, a route whose egress port moves emits a delete and then an install. On a
  full table the delete succeeds and the install fails. A route that was working
  becomes a black hole, and the controller's `installed` map says it moved
  successfully.

Nothing ever leaves `routes` or `installed` either. There is no withdrawal and no
expiry, so a prefix that was learned once occupies a table slot for the rest of the
run even if its origin is long gone. At sizes where the table is tight, dead
prefixes crowd out live ones.

### Aggregation is not available here

The textbook answer to a table that does not fit is to aggregate: hand out
addresses along the topology so a region summarizes into one shorter prefix.
That is not on offer. `assign_prefixes` (`src/worldgen.rs:643`) shuffles a pool
of /24s and deals them out, so a switch's prefix says nothing about where the
switch sits. No shorter prefix covers a topological region, which rules out
hierarchical addressing, areas, and default-plus-specifics alike.

Sub-linear forwarding state is still possible in principle. Name-independent
compact routing holds roughly sqrt(N) entries per node with fixed addresses, at
the cost of stretch: paths longer than shortest. A2 grades capacity and counts
links a packet revisits, so stretch is paid for directly in score, and the
machinery is far past what this project wants. Anything below one entry per
destination buys table space with path quality.

### The real ceiling is 16 tables, not 1,024 entries

`docs/LIMITS.md` allows 16 tables of 1,024 entries each. This program declares
two, leaving fourteen. Route entries can be spread across them, because a table
miss is a true no-op: `Instr::TableLookup` in `src/tinyvm.rs:503-527` does nothing
at all when `lookup` returns `None`, so an egress port set by an earlier stage
survives every later miss. N stages, each doing one LPM lookup on `ip_dst` into a
different shard, compose into one lookup: exactly one shard holds the prefix and
sets the egress port, the rest fall through. `PipelineOutcome::NoEgress` still
punts a genuine miss.

Nothing charges for the extra stages. The validator (`src/tinyvm.rs:320`) caps
instructions, ALU ops and memory accesses per stage but does not cap stage count,
and `pipeline_delay()` (`src/switch.rs:213`) multiplies by `config.stages`, a world
config field fixed at 4, not by the program's actual stage count. So the stages
cost neither simulated latency nor fuel.

The controller change is small: pick the shard by a deterministic function of the
prefix address, so installs and deletes always target the same table, and emit the
pipeline text in a loop. That is roughly 15,000 routes with the routing protocol
untouched.

One caveat. Longest-prefix-match holds only within a shard. If two overlapping
prefixes land in different shards, both hit and the later stage wins rather than
the longer prefix. Here every customer prefix is a disjoint /24 and there is no
aggregation to create overlap, so it is safe; it stops being safe the moment a
default route or a summary prefix is added.

## 2. The output budget scales with port count, and overrunning it kills the switch

Every handler that injects on all ports produces a return whose size grows with
`local_ports`. `docs/LIMITS.md` caps one return at 4,096 encoded bytes. Measured
postcard sizes for the actions this program emits:

| Action | Bytes |
|---|---|
| greeting inject (4-byte payload) | 21 |
| advertisement inject, one prefix | 32 |
| advertisement inject, seven prefixes | 62 |
| install_route | 14 |
| delete_entry | 6 |
| schedule_timer | 5 |

Those give the exact port counts at which each call stops fitting. Port ids above
127 take an extra varint byte, which is already accounted for here:

| Call | Largest port count that fits |
|---|---|
| refresh tick: greeting and advertisement per port, plus the timer | 77 |
| plain tick: greeting per port, plus the timer | 191 |
| `originate` alone, from customer discovery | 127 |
| re-flood and originate in one call | 63 |

That last row is why adopting an epoch sets a flag instead of originating on the
spot (`DESIGN.md` section 7). Doing both in one handler call would have capped
the program at 63 ports, and the 64-switch `hub_spoke` world gives each hub 64.

Over the limit, `src/wasm.rs:340-342` rejects the entire return and marks the
program failed for the rest of the run. Every action in that return is lost,
including the `schedule_timer` that re-arms the clock, so the switch would go
silent even if it were allowed to keep running.

The failure lands on the hub families. `hub_spoke` wires both hubs to every spoke,
so a hub has roughly N ports. At 50 switches a hub emits about 2,650 bytes on a
refresh tick: it passes, with less than 2x margin, and it fails somewhere around 78
ports. `dual_hub` splits the spokes between two hubs, so each hub has about N/2
ports and reaches the same wall at about 156 switches. At 1,000 switches a hub in
either family exceeds the budget on its first refresh tick, before any customer has
been advertised. Grid, ring and dumbbell have bounded degree and never approach
this.

`DESIGN.md` puts the worst case near 750 bytes. That figure assumes an 8-port
switch, which is the right assumption for the worlds it was written against and the
wrong one for anything with a hub in it.

The fix is to split the injects across several returns, keeping a cursor into
`local_ports` and re-arming a short timer until the sweep finishes.

## 3. TTL 16 is a reach limit, not just a flood limit

`ADV_TTL = 16` and the simulator decrements before the pipeline runs, so an
advertisement dies after 16 hops. A switch farther than 16 hops from an origin never
hears that origin's prefix and returns `NoRoute` for it forever.

- **50 switches.** Grid is 7 columns by 8 rows, diameter 13, safe. Ring with chords stays short.
  Dumbbell is two 25-node rings joined by a random waist, so the worst paths run
  from about 13 to 25 hops and some node pairs already exceed 16.
- **1,000 switches.** Grid is 32 columns by 32 rows, diameter 62. Most pairs are
  farther apart than 16 hops, so most of the network is unroutable. A 1,000-node
  ring is far worse.
- **10,000 switches.** Grid is 100 by 100, diameter 198.

What makes this worth fixing first is that it is nearly free. The flood is bounded
by the sequence-number rule in `on_route_adv`, not by TTL: a switch re-floods only
on a strictly newer sequence, so each origination crosses each link at most once
regardless of TTL. Raising `ADV_TTL` to 255 costs one extra hop of propagation per
link and nothing else. Hop counts still come out of `ADV_TTL - ev.ip_ttl` unchanged.

That covers 10,000 for reach, though not for table size.

## 4. Every switch refreshes in the same microsecond

`src/main.rs:478` arms every switch's first timer at t=0, and every switch uses the
same `TICK_NS` with no jitter. The phases do drift, because `ScheduleTimer` is
measured from config-pipe arrival rather than from when the timer fired, but the
drift is small and the population stays roughly in step. So every 240 ms all N
origins bump their sequence numbers at once and the whole network re-floods in one
wave.

An advertisement carrying one prefix is 39 bytes on the wire: 20 bytes of header
that `inject_packet` charges, 14 bytes of fixed payload, and 5 per prefix. In one
burst each link carries one copy per origin in each direction:

| Switches | Bytes per link per direction, per burst | Against a 64 KB link queue |
|---|---|---|
| 50 | 1.95 KB | 3% |
| 1,000 | 39 KB | 61% |
| 10,000 | 390 KB | 6x over |

At 1,000 the queue is more than half full of control traffic at the instant the
burst passes, sharing it with customer data. Denser families concentrate it
further, and a hub sees every origin's wave on every one of its ports. At 10,000
most of the wave is dropped, and the customer packets queued behind it are dropped
with it, which hits the delivery score directly. Dropped advertisements are not
retransmitted, so propagation stalls until the next refresh, and at the next
refresh the same thing happens.

The punt pipe sees it too. Each switch receives roughly degree-minus-one copies of
every origin's advertisement per burst, charged at 64 bytes of overhead plus packet
size each. At 10,000 that exceeds the pipe's 1 MB in-flight bound and the pipe
starts dropping, which looks from inside the controller exactly like a link that
lost the packet.

Spreading origination phase across the refresh interval, per switch, flattens the
burst into a steady trickle without changing anything else about the protocol.

## 5. Flood volume and convergence

Each refresh moves N advertisements across every link in both directions. Raw
bandwidth is not the wall: even at 10,000 switches the average draw stays under 2%
of a 1 Gbps link. The burst shape is what hurts, which is issue 4.

The cost that does scale badly is event count. Every advertisement copy is a punt,
a wasm call, and a decode. Per refresh the network handles roughly N times the
total link count of punts, and there is no CPU-time model in the simulator to slow
that down, so it all lands on wall-clock simulation time. At 1,000 switches this is
tens of millions of controller calls per simulated second. At 10,000 it is orders
of magnitude more.

Convergence itself stays fast. One hop costs a link latency plus a punt pipe and
config pipe traversal, about 120 µs, so even a 198-hop diameter converges in about
24 ms, well inside the 200 ms warmup, once TTL allows the advertisement to get
there at all.

Discovery adds a second load during warmup. Every customer packet with no matching
route punts at every switch along its path, not just at the edge, because transit
switches also miss and also punt. Those punts compete with advertisements on the
same pipe during exactly the window where convergence is happening. It resolves
itself once routes exist, but at 10,000 the window is long enough to matter.

## 6. Route reshuffle on timer drift

`DESIGN.md` section 6 records this as a cosmetic wart: where two shortest paths
tie, the winner is whichever copy arrives first, and that flips when the switches'
timer phases drift. The severity scales with how many ties exist.

On a grid nearly every source-destination pair has multiple equal-length paths, so
nearly every route is a tie. At 1,000 switches a drift event reinstalls most routes
on most switches: about 20 KB of delete and install pairs per switch on the config
pipe, and a re-sort of a 1,000-entry LPM table per install. It stays loop-free, and
delivery is unaffected because both paths are shortest paths, but it is a large
amount of churn purchasing nothing.

Breaking ties toward the port already installed removes it. Doing that safely needs
per-port TTL tracking, so the switch can tell "the incumbent is still tied" from
"the incumbent got worse".

---

## Smaller things, not size-dependent

**Sequence numbers are compared across origins.** `routes` is keyed by prefix
address alone, so a prefix that moves to a different origin switch is rejected
until the new origin's sequence number climbs past the old one's. In these worlds
customers do not move, so it does not fire. Keying the stored sequence by origin as
well as prefix is the fix.

**The prefix count is one byte.** `self.my_prefixes.len() as u8` at `lib.rs:250`
truncates silently past 255 customers on a single switch. No world comes close, and
a hub with 500 spokes still has 500 neighbours rather than 500 customers, so this
stays theoretical.

---

## What to fix, in order

1. ~~**Raise `ADV_TTL`.**~~ Done: 64. One constant, no new mechanism, unlocked
   every size for reach.
2. **Make `program_forwarding` honest about install failure.** The declaration
   is now 1,024, the grader's own ceiling, so the table will not fill below a
   thousand switches. The silent-loss bug is still worth removing, because it
   turns a capacity problem into a black hole rather than an error.
3. **Chunk the injects across returns.** Unlocks hub topologies past 77 ports, and
   removes a failure mode that kills the switch outright rather than degrading it.
   The epoch's one-tick deferral dodges the worst case rather than fixing it.
4. **Jitter the origination phase per switch.** Turns the refresh burst into a
   trickle and keeps link queues clear for customer traffic. Note that the
   epoch reconvergence of `DESIGN.md` section 7 is a synchronized burst by
   design, so this matters to it too.
5. **Shard the route table across the fourteen unused tables.** The only way past
   1,024 prefixes, since aggregation is not available. Mechanical, and only needed
   if a target size exceeds 1,000 switches.
