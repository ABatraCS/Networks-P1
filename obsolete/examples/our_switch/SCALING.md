# our_switch — where the design breaks as the network grows

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

`DESIGN.md` describes a link-state flood that passes every Part 1 and Part 2
world. Those worlds have 5 to 15 switches. This document asks what happens at 50,
1,000, and 10,000 switches, assuming the same shape of world: one customer app per
switch, one /24 per customer, the same link and pipe configuration.

The short answer. At 50 switches the design holds, with one topology family
already close to a wall. At 1,000 it breaks on two hard limits before any
performance question arises. At 10,000 the flooding model itself is the wrong
shape, and a single area is no longer the right decomposition.

This was rewritten when the routing changed from distance-vector to link-state.
Two of the original six issues are gone outright, one is gone as a correctness
problem, and the shortest-path search is a new cost that did not exist before.

---

## Summary

| Issue | 50 | 1,000 | 10,000 |
|---|---|---|---|
| 1. Route table capacity, 1,024 per table | fine | at the ceiling; trimmed, not silently lost | needs sharding across tables |
| 2. 4,096-byte output budget vs port fan-out | hub_spoke near half budget | any hub dies at t=0, permanently | same |
| 3. ~~TTL caps reach~~ — fixed, TTL 255 and the flood is bounded by sequence | fine | fine | fine |
| 4. ~~Synchronized refresh bursts~~ — fixed, phase is offset by `switch_id` | fine | fine | spread over a 1 s refresh |
| 5. Flood volume, N advertisements per link per refresh | negligible | tolerable bandwidth, heavy event load | impractical |
| 6. ~~Tie reshuffle on timer drift~~ — fixed, ties break on ids | fine | fine | fine |
| 7. **New:** advertisement size grows with node degree | hub at 108 B | hub at ~4 KB, at the input ceiling | fatal for a hub |
| 8. **New:** the shortest-path search is O(V + E x degree) per change | negligible | ~10% of the fuel budget | over budget without an incremental search |

Issue 2 is a hard wall: the program stops working correctly, permanently. Issues 1,
7 and 8 become walls at the sizes named. Issue 5 is cost.

**What the rewrite fixed.** Issue 3 is gone because the TTL is no longer a distance
metric — the strictly-newer-sequence rule bounds the flood, so the TTL is only a
loop guard and sits at 255. Issue 4 is gone because the refresh phase is offset by
`switch_id`. Issue 6 is gone because ties break on the lowest
`(neighbour id, port)` pair rather than on arrival order; the measurement that
named it — a hub reinstalling ~400 entries per 100 ms forever — is now 276 installs
across a whole run. Issue 1 is no longer a *silent* loss: `compute_desired` trims
to the declared ceiling deterministically, and `installed` records only what was
actually emitted, so the capacity problem stays a capacity problem instead of
becoming a black hole.

---

## 1. Route table capacity

> **The silent-loss bug this section was named for is fixed.** `compute_desired`
> trims to the declared ceiling in a deterministic order, and `installed` records
> only the actions actually emitted, so a full table now means a route that is
> missing rather than one the controller wrongly believes it installed. The
> capacity analysis below stands unchanged.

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

## 3. TTL as a reach limit — fixed

> **No longer applies.** The TTL stopped being a distance metric when the
> advertisement stopped carrying distances: the strictly-newer-sequence rule bounds
> the flood on its own, so the TTL is only a loop guard and sits at 255. Reach is
> now bounded by the database, not by a hop count. Kept for the record.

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

## 4. Every switch refreshes in the same microsecond — fixed

> **No longer applies.** The refresh fires when
> `(tick + switch_id) % LSA_REFRESH_TICKS == 0`, so originations are spread evenly
> across the refresh interval instead of landing together. The synchronized epoch
> reconvergence that made this worse is gone with the epoch. Kept for the record.

`src/main.rs:478` arms every switch's first timer at t=0, and every switch uses the
same `TICK_NS` with no jitter. The phases do drift, because `ScheduleTimer` is
measured from config-pipe arrival rather than from when the timer fired, but the
drift is small and the population stays roughly in step. So every 200 ms all N
origins bump their sequence numbers at once and the whole network re-floods in one
wave.

An advertisement carrying one prefix is 35 bytes on the wire. In one burst each
link carries one copy per origin in each direction:

| Switches | Bytes per link per direction, per burst | Against a 64 KB link queue |
|---|---|---|
| 50 | 1.75 KB | 3% |
| 1,000 | 35 KB | 55% |
| 10,000 | 350 KB | 5x over |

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

## 6. Route reshuffle on timer drift — fixed

This used to be the design's largest source of pointless work: where two shortest
paths tied, the winner was whichever copy arrived first, and that flipped whenever
the switches' timer phases drifted. On a grid nearly every pair has multiple
equal-length paths, so nearly every route was a tie.

The shortest-path search breaks ties on the lowest `(neighbour id, port)` pair,
reduced across a whole level before the level is committed. The answer is therefore
a function of switch ids and port ids alone — never of arrival order, timer phase,
or map iteration order, which is also why the database and every intermediate are
`BTreeMap`s rather than `HashMap`s.

Measured on `hard-hub_spoke-f001`, installs into `T_ROUTE` after t=200 ms:
**3,564 under the old scheme, 276 under this one.** On `hard-grid-f001`, 1,880
against 184. The remaining installs are real topology changes.

---

## 7. Advertisement size grows with node degree

An advertisement is `11 + 4n + 5p` bytes for `n` neighbours and `p` prefixes. The
distance-vector version carried only prefixes, so its size was independent of how
many cables a switch had; this one names every neighbour, so a hub's advertisement
grows linearly with its fan-out.

| | degree | advertisement |
|---|---|---|
| leaf | 1 | 20 B |
| grid interior | 4 | 32 B |
| `hard-hub_spoke` hub | 23 | 108 B |
| 1,000-switch hub | 999 | ~4,006 B |

The wall is not bandwidth, it is the **4,096-byte input ceiling**. `PuntEventW`
carries the whole payload, and a punt that encodes above 4,096 bytes does not drop
— it kills the program that receives it, for the rest of the run. So a hub with
about a thousand ports produces an advertisement that murders every one of its
neighbours. The neighbour count is also a single byte, truncating silently past 255.

Real OSPF has the same shape of problem and answers it by splitting the domain into
areas, so no single advertisement ever describes a thousand adjacencies. That is
the fix here too, and it is a large one.

---

## 8. The shortest-path search costs fuel that nothing used to

The old handlers looped over local ports or over one advertisement's prefixes.
This one runs a breadth-first search over the whole database on every change.

Per search: `V` nodes, `E` edges, and the bidirectional check does a linear
`contains` over the far node's neighbour list for each edge considered, so the cost
is roughly `O(V log V + E x degree)` with a `BTreeMap` factor on top.

| switches | edges | rough ops per search |
|---|---|---|
| 24 | 40 | ~2,000 |
| 1,000 | 3,000 | ~400,000 |
| 10,000 | 30,000 | ~5,000,000 |

Against a 4,000,000-instruction ceiling *per call*, 1,000 switches is comfortable
and 10,000 is over — and a reconcile can run on every accepted advertisement, so
during a reconvergence storm that is the cost per punt, not per tick.

Three things buy headroom before the architecture has to change. Sorting each
advertisement's neighbour list at the origin turns the `contains` into a binary
search. Coalescing the reconcile to once per tick during a burst trades up to one
tick of latency for a bounded recompute rate. And an incremental search — only
recomputing the subtree an advertisement actually disturbed — is what real
implementations do, at a substantial cost in complexity.

---

## Smaller things, not size-dependent

**~~Sequence numbers are compared across origins.~~** Fixed by the rewrite. The
database is keyed by origin, so each switch's advertisements are sequenced
independently and a prefix that moves between switches is resolved by the search —
nearest origin wins, lowest id breaks the tie — rather than by a sequence race.

**The prefix and neighbour counts are one byte each.** Both truncate silently past
255. No world comes close on prefixes. The neighbour count is the one that matters,
and issue 7 covers it.

**There is no database resynchronisation after a partition heals.** Each side holds
advertisements that went stale while it was apart, bounded by the 1 s refresh. Not
score-affecting on any shipped family; `DESIGN.md` section 7 has the analysis and
the fifteen-line fix.

---

## What to fix, in order

1. ~~**Raise the advertisement TTL.**~~ Done, and then made irrelevant: the flood
   is bounded by the sequence number, so the TTL is a loop guard at 255.
2. ~~**Make the installer honest about failure.**~~ Done. `compute_desired` trims
   to the declared ceiling deterministically, and `installed` records only actions
   actually emitted, so a full table is a missing route rather than a black hole.
3. ~~**Jitter the origination phase per switch.**~~ Done: the refresh is offset by
   `switch_id`, and there is no longer a synchronized epoch reconvergence to
   worry about.
4. **Chunk the injects across returns.** The one remaining hard wall, and the only
   issue here that kills a switch outright rather than degrading it. The route diff
   already measures itself against the budget and defers what does not fit; the
   *flood* does not, deliberately, so this is the piece to do next. Unlocks hub
   topologies past roughly 30 ports.
5. **Sort each advertisement's neighbour list at the origin.** Two lines, turns the
   bidirectional check's linear scan into a binary search, and buys most of the
   headroom issue 8 needs.
6. **Shard the route table across the fourteen unused tables.** The only way past
   1,024 prefixes, since aggregation is not available. Mechanical, and only needed
   if a target size exceeds 1,000 switches.
7. **Split the domain into areas.** The answer to issues 5, 7 and 8 at once, and
   the only one of these that is a redesign rather than a patch.
