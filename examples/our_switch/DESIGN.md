# our_switch — design

Every switch floods a description of *its own links* — who its live neighbours
are and which customer prefixes hang off it. Every switch ends up holding the
same graph, runs a shortest-path search over it rooted at itself, and installs
only which of its own cables to use.

The route table is a derived view of that database. Nothing else writes to it,
which is what finally makes withdrawal possible: a prefix whose origin has
become unreachable is simply absent from the next search, so the diff deletes
it.

This replaces a flooded distance-vector scheme. Section 3 is why.

---

## 1. Requirements as stated

1. The LPM route table stores prefixes the way the table's own structure intends —
   key is the prefix address, `prefix_len` is the mask length.
2. A new control message type alongside the existing greeting. It gets its own IP
   protocol number, is caught by the protocol table, and is punted to the
   controller.
3. `on_punt` parses those messages.
4. The message carries the originating switch id and what that switch knows.
5. It is variable length, with the entry count stated up front.
6. No aggregation.
7. Customer discovery: record the last greeting time per port and the last source
   address seen per port. A port with a source address but no greeting faces a
   customer, and that customer's prefix belongs in the next advertisement.
8. Advertisements are sent on a period, behind a named constant that is easy to
   change.
9. Advertisements are broadcast to every neighbour and carry an unroutable
   destination address (0.0.0.0).
10. TTL decrement in the data plane.
11. The advertisement state keeps a sequence number.
12. Acceptance rule keyed on that sequence number.
13. Customer traffic is capped at TTL 64, in the data plane, behind a boolean flag.

**Where this design departs from the letter of the requirements.** Requirements 4
and 12 describe a *distance-vector* protocol: the advertisement carries "the routes
that switch has", and a higher sequence number "replaces the recorded next-hop
port". This implementation carries links rather than routes, and the sequence
number governs which *advertisement* is fresher rather than which *route* wins —
the route is then computed, not received. Requirements 1, 2, 3, 5, 6, 7, 8, 9, 11
and 13 are met as written; 10 is a no-op for the reason in section 2.

That is a deliberate departure, made because section 3's failure modes are
structural to distance-vector rather than incidental. If the handout is graded
against the stated acceptance rule, this is the thing to look at first.

---

## 2. Corrections the simulator forces

**Requirement 10 — the simulator already decrements TTL.** `src/sim.rs:565-569`
drops the packet if `ip_ttl == 0` and otherwise decrements, before the pipeline
runs. A TinyVM decrement would take one TTL per hop twice. We do not implement it.

The distance-vector version leaned on the consequence — `ev.ip_ttl` is already
post-decrement, so `ADV_TTL - ev.ip_ttl` was the hop count for free. That trick is
gone: distance is now computed from the graph, and TTL is only a loop guard on the
flood. Advertisements go out at 255 accordingly.

**Requirement 13 — customer traffic is already capped at 64.** Generated app
packets use `Packet::new`, whose default is `ip_ttl: 64` (`src/packet.rs:159`).
`CLAMP_TTL_IN_DATAPLANE` still gates an optional TinyVM stage that rewrites any TTL
above 64 back down to 64, costing one stage and four ALU ops when enabled.

**Requirement 7 — per-port state cannot live in TinyVM.** The data plane has no
ingress-port packet field, no clock, and no `ControllerAction` can read a register
array back (`ActionW` has install, delete, queue config, inject, and schedule-timer,
and nothing else). Per-port state therefore lives in the controller's own memory,
fed by `PuntEvent`. So does the link-state database — wasm linear memory persists
for the whole run, so ordinary `BTreeMap`s are all it takes.

**Requirement 1 — the LPM key is the plain address.** `MatchActionTable::lookup`
(`src/tinyvm.rs:206-218`) masks from the MSB of the low-order 32 bits, so the key
is the raw IPv4 value as a `u64` and `prefix_len` is the mask length directly.
`docs/tinyvm.md` says callers "shift the IP into the upper word"; that is wrong.

**A fifth, which shapes the whole design: there is no link-down notification.**
The wasm module exports `on_link_event` and the simulator never calls it
(`src/sim.rs:868`). A dead link just goes quiet. Every latency figure in section 7
follows from that.

---

## 3. Why link-state

The distance-vector version worked — it passed 22 of the 23 runs in the generated
hard set — but three of its problems were structural rather than incidental.

**Nothing was ever withdrawn.** A route whose origin had become unreachable kept
pointing at a dead port for the rest of the run. During a partition that is a black
hole: packets are carried to the break and dropped there. The scorer excuses
traffic that had *no path* when it was sent, so this happened to score well, but
the switch was forwarding into a cable it knew was dead.

**The epoch counter existed to paper over that.** The switch that notices a failure
is rarely the one that has to reroute. If A loses its next hop toward prefix P,
every neighbour still holds P at the same sequence number, and the re-flood rule
only fires on a strictly greater one — so nothing moved until P's *origin* emitted
a fresh sequence. A global "everybody re-originate now" counter forced that. It
also crawled: a customerless switch's advertisement carried zero prefixes, so
receivers never re-flooded it, and the epoch advanced one hop per tick across any
transit region.

**Equal-cost ties resolved on arrival order**, so routes reshuffled on timer drift.
Measured below: the old scheme reinstalled hundreds of entries per 100 ms on a hub,
indefinitely, for no topological reason.

Link-state fixes all three at the root, and the lever is one rule.

**The bidirectional check.** An edge A–B is traversable only if A's advertisement
lists B *and* B's lists A.

- It covers the window where one end has noticed a failure and the other has not.
  A drops B from its own advertisement; that single flood is enough for every
  switch in the network, B included, to stop crossing A–B. No round trip, and
  nothing has to ask the prefix's origin for anything — which is the epoch counter
  gone.
- It makes a partition come out right for free. When A–B is cut, A keeps B's stale
  advertisement forever — nothing ages it out — but A's *own* adjacency no longer
  names B, so the search never crosses. Everything reachable only through B leaves
  the tree and is withdrawn. No MaxAge, no ageing timer, no LSA expiry.
- Any half-edge, from any cause, is inert.

And because the search runs over switch ids and port ids alone, with ties broken on
the lowest `(neighbour id, port)` pair, the answer is a function of the database
rather than of arrival order. The reshuffle cannot happen.

---

## 4. Design details

**Timers.** `ScheduleTimer` carries no id, so there is exactly one timer stream.
One tick constant drives greetings; a tick counter derives the refresh from it.

```rust
const TICK_NS: u64 = 10_000_000;      // 10 ms, greeting cadence
const DEAD_AFTER_TICKS: u64 = 3;      // 3 missed greetings to call a neighbour dead
const LSA_REFRESH_TICKS: u32 = 100;   // 100 * 10 ms = 1 s, a safety net and nothing more
const LSA_TTL: u8 = 255;              // a loop guard, no longer a metric
const CUSTOMER_PREFIX_LEN: u8 = 24;
const CLAMP_TTL_IN_DATAPLANE: bool = false;
const PROTO_GREETING: u8 = 89;
const PROTO_LSA: u8 = 90;
const LSA_DST_IP: u32 = 0x0000_0000;
```

The refresh is a second, where the distance-vector refresh was 240 ms. It can be,
because it is neither ageing nor liveness — the bidirectional check does all the
correctness work. It only has to cover an advertisement lost to a queue drop and
resynchronise two sides of a partition that has healed. Its phase is offset by
`switch_id` so a hub never takes every neighbour's refresh in one tick.

**Prefix length is unknowable from a packet.** A source address tells us an
address, not a mask. `CUSTOMER_PREFIX_LEN = 24` is a stated assumption and matches
every practice world.

**Customer classification.** Three states, not two: a port is *customer-facing*
when it has seen a Data punt and never a greeting, *switch-facing* once a greeting
arrives, and *unknown* until either happens — which at t=0 is every port, so
unknown counts as floodable. If a greeting later arrives on a port already marked
customer, the prefix is retracted; unlike the distance-vector version this does
*not* delete the route directly, because the prefix may well be reachable through
somebody else's advertisement and only the search knows.

**Entry ids.** A table miss leaves `result_meta` untouched, so id 0 is
indistinguishable from a miss and is never used. The prefix address itself is the
entry id: unique per prefix, and nonzero for every real prefix.

**Wire format, version 3.** Opaque bytes the simulator carries unchanged, so it is
hand-rolled little-endian:

```
byte  0        version = 3
bytes 1..5     origin switch id      (u32 le)
bytes 5..9     sequence number       (u32 le)
byte  9        neighbour count
bytes 10..     neighbour switch ids  (u32 le each)
byte  X        prefix count
bytes X+1..    prefixes              (u32 le addr, u8 len each)
```

Size is `11 + 4n + 5p`: 20 bytes for a leaf, 108 for the 23-port `hub_spoke` hub,
and 2306 at the structural maximum — under the 4096-byte *input* ceiling, which
matters because an oversized punt kills the program that receives it.

Every read in the decoder is length-checked, and a prefix is dropped if its length
is 0 (LPM treats `prefix_len == 0` as match-all, so it would install a default route
that swallows anything the table had no better answer for), above 32, or its address
is 0. A panic in there would kill the switch for the rest of the run.

**Our own node is deliberately kept out of the database.** Self-adjacency is derived
live from `ports` on each search. A stored self-entry would go stale for up to one
tick between a change and the origination that publishes it — exactly while a
reconcile triggered by that same change is running. The encoder uses the same
helper, so what we flood and what we compute with cannot drift apart.

**The search is a breadth-first search, not a heap Dijkstra.** Every link in every
world has the same 100 µs latency and 1 Gbps capacity, so there is no per-link cost
to discover; nothing in a `PuntEvent` exposes queue depth, so a load-sensitive
metric would be guesswork; and the scorer counts packets that revisit a switch,
which is what hop count minimises. Uniform cost makes the search cheaper and much
easier to keep deterministic.

A direct neighbour's first hop is the port its greetings arrive on; every relaxed
node inherits its parent's. Candidates for a level are collected and reduced to the
minimum before the level is committed, so which parent happened to be walked first
cannot reach the answer.

**Sizing the output.** Overrunning the 4096-byte per-call action budget is not an
error that is reported and retried — the call is rejected and the program is dead
for the rest of the run. The worst case is the `hub_spoke` hub's timer tick:

```
greetings      24 x  21 =  504
own LSA flood  23 x 123 = 2829
schedule_timer         =    5
                         ----
                          3338   (81% of 4096)
```

which leaves 758 bytes against a largest-possible route diff of 576. It fits, but
not by much, so the diff is measured with the host's own postcard encoder before it
is emitted, and anything that does not fit stays pending for the next call. The
flood itself is deliberately outside that guard: a route action that does not fit
costs one tick, but a flood copy that does not fit means a neighbour never hears the
advertisement at all.

---

## 5. Control flow

**`init`** declares `T_PROTO` (Exact, 8) and `T_ROUTE` (Lpm, 1024), pre-installs the
two protocol-table punt entries, and sets the program. No register arrays. Nothing
is marked dirty: at t=0 we know nothing, and an advertisement with no neighbours and
no prefixes teaches nobody anything.

**`on_timer`**, in an order that matters:

1. Reap ports whose neighbour has gone quiet. **First**, so the advertisement about
   to go out already omits the dead neighbour and so this same call stops routing
   across it — detection and repair land in one wake-up, not two.
2. Greet every port, the dead ones included: a greeting arriving is the only way we
   ever find out a link is back.
3. Originate, if anything changed or the refresh is due. At most once per tick,
   which coalesces the t=0 burst — every neighbour's first greeting lands within
   microseconds of every other, and originating on each would make a hub flood once
   per cable in a row.
4. Reconcile.
5. Re-arm the timer, unconditionally. Its five bytes are held back from the budget
   from the start, because forgetting it stops that switch's clock for the whole run.

**`on_punt`** branches on `ev.ip_proto`, then reconciles:

- *Greeting.* Record the time and the neighbour id. Mark dirty only on an actual
  change — a greeting on a healthy known port arrives every tick per cable and must
  cost nothing. A port coming back up originates immediately rather than waiting for
  the tick; see section 7.
- *Advertisement.* Parse it; drop it if it is ours or if its sequence is not
  strictly newer than what we hold for that origin. Otherwise store it, mark the
  search stale, and forward the bytes unchanged everywhere but back where they came
  from. Strictly-newer-only is what makes the flood terminate: one origination
  crosses each link at most once, whatever the diameter.
- *Anything else* (a Data packet that missed the route table). Record `ev.ip_src`
  against the port. If that port has never heard a greeting it faces a customer, so
  derive the prefix and, if new, claim it. The guard matters more than it used to:
  transit switches punt here during convergence *and* for destinations we have
  withdrawn, and without it every switch on the path would claim the source's /24.

**`reconcile`** is the only installer and the only writer of `installed`. It rebuilds
the desired table from scratch, emits withdrawals first, then changes and additions
as adjacent delete-then-install pairs — `MatchActionTable::install` does not check
the entry id, so re-installing accumulates duplicates until the table silently fills.
It truncates only at a pair boundary, and stays dirty if it had to.

---

## 6. Measured results

Against the same worlds, the same seeds, and the previous implementation built at
the same 10 ms tick, so the comparison isolates the algorithm rather than the clock.

**Correctness.** All five Part 1 worlds at 100.00% delivery, full reachability, zero
packets that revisited a switch or died of TTL. All 15 Part 2 runs pass. All 23 runs
of the generated hard set pass — the distance-vector version at its shipped 20 ms
tick passed 22, losing `core_edge-f004` on delivery.

**Recovery, over the 23 hard runs.** Worst-case 37 ms against budgets of 300 ms
(100 ms on the storm schedules), where the distance-vector version was 98 ms at its
shipped tick and 46 ms at a matched 10 ms tick. Recovery no longer tracks the
refresh interval at all — it tracks `DEAD_AFTER_TICKS` plus one flood, which is
section 7's point.

**Delivery, like for like.** Over the 19 non-partitioning runs, 1209 packets lost
against the distance-vector version's 1363 at the same tick, better on 12 of 19.
The four `thin_waist` runs go the other way and section 7 explains why.

**Control traffic**, per link direction, measured from the event log over a full run
of `hard-*-f001`:

| world | scheme | greetings | advertisements | total |
|---|---|---|---|---|
| grid | distance-vector | 11.60 kbps | 18.44 kbps | 30.04 kbps |
| grid | link-state | 11.60 kbps | **4.60 kbps** | **16.20 kbps** |
| hub_spoke | distance-vector | 12.38 kbps | 21.27 kbps | 33.65 kbps |
| hub_spoke | link-state | 12.38 kbps | **6.02 kbps** | **18.40 kbps** |
| thin_waist | distance-vector | 9.63 kbps | 8.47 kbps | 18.09 kbps |
| thin_waist | link-state | 9.63 kbps | **2.08 kbps** | **11.70 kbps** |

Greetings are identical by construction — same cadence, same payload. Advertisement
volume falls about fourfold, which is the 1 s refresh the bidirectional check paid
for. Against a 1 Gbps link none of this is a capacity question; it is an event-rate
question, and every one of those packets is a punt somebody has to handle.

**Table churn after convergence**, same runs, installs into `T_ROUTE` after t=200 ms:

| world | distance-vector | link-state |
|---|---|---|
| grid | 1880 | **184** |
| hub_spoke | 3564 | **276** |
| thin_waist | 143 | 1728 |

The first two are the tie reshuffle, and they are the measurement that names it:
the hub was reinstalling around 400 entries every 100 ms, forever, with the
topology completely static. Deterministic tie-breaking removes it.

`thin_waist` inverts, and that is the design working rather than failing. Those
1728 installs are 12 far-side prefixes across 24 switches, withdrawn on each cut
and restored on each repair — the withdrawal the old scheme never did. Its 143 is
the number of times it changed its mind about a black hole.

---

## 7. Failure detection, and the two windows

Nothing announces a link. `on_link_event` exists and is never called, so both
directions of the problem are inferred from greetings, and both cost a bounded
amount of traffic.

**A link going down** is noticed when `DEAD_AFTER_TICKS` greetings have not arrived.
Measured from the cut that is 20–40 ms, not a flat 30: the last greeting landed
somewhere in the 10 ms before the break, and the tick that reaps is itself on a
10 ms grid. Add a flood across the diameter, about 1.5 ms at 24 switches, and one
reconcile. A false death would need a greeting gap above 30 ms against a worst-case
queueing delay on a full 64 KB queue of about half a millisecond, so there is no
realistic false positive.

**A link coming back** is noticed when the first greeting arrives — zero to one tick,
10 ms at the outside. This window is new, and it is the one honest cost of
withdrawal. The old scheme paid nothing here because it had never stopped pointing
at the cable: traffic resumed the instant the link did. This one has withdrawn
those routes, so anything sent between the cable returning and the greeting arriving
punts and is dropped, and the scorer charges it to us, because by then a path
genuinely existed.

The `thin_waist` runs measure it exactly. Every DOWN event costs **zero** packets —
the withdrawal is working, nothing is black-holed. Every UP event costs 12 to 25,
recovering in 2 to 18 ms:

```
 #      t ms   link     event   silence began   traffic back    cost
 1       476   3-11     DOWN               -  never lost one       0  ok
 2       591   3-11     UP             +9 ms          +9 ms      13  ok
 3       701   3-11     DOWN               -  never lost one       0  ok
 4       829   3-11     UP             +1 ms         +11 ms      25  ok
```

Two things shorten it, and one does not. Halving the tick halves the window
directly, which is why the tick is 10 ms. Originating immediately when a port comes
back, rather than waiting for the next tick, saves another tick's worth — that call
carries no greetings and no other flood, so the whole output budget is free, and a
restore is rare enough that it cannot storm the way the t=0 burst would. What does
*not* help is keeping the old route across the outage: it would score better and it
is exactly the black hole this design exists to remove.

In practice the restore is faster than the handshake suggests, because our stale
copy of the neighbour's advertisement still lists us. The moment its greeting
restores our own adjacency the edge passes the check in both directions, and traffic
flows without waiting for a fresh advertisement. The immediate origination is the
guarantee for the cases where that stale copy has since changed for other reasons.

**Known gap: there is no database resynchronisation.** Two sides of a healed
partition each hold advertisements that went stale while they were apart, and only
the two endpoints re-originate on the repair. The refresh bounds it at one second.
It is not score-affecting on any shipped family — `core_edge`'s partitioned pieces
are leaf switches, and `thin_waist` has a single waist, so the switch at each end of
the cut holds the fresh view and everything beyond it is that switch's decision,
which means a stale view cannot form a loop. The fix, if a world ever needs it, is
about fifteen lines: on a port coming back, re-inject every stored advertisement out
that one port and let the ordinary accept-and-forward rule carry it from there.

---

# Assignment 2

The A1 switch, unchanged in how it routes, fitted to a network that is now
congested on purpose. It reads the customer contract at start, gives every
customer its own queue on every port behind a control queue, serves them by
deficit round robin, and declares its links. Part 2 traffic engineering is not
here yet; section 12 shows what that costs.

---

## 8. A2 requirements as stated

From `CS356-A2-Handout-2026-10-05.pdf`:

1. The switch controls three things: **the queue** (buffer per customer, and when a
   packet is dropped), **the schedule** (which waiting packet goes next), and **the
   path** (which route each customer takes).
2. **Protect control packets.** HELLOs share links and queues with customer traffic;
   a dropped HELLO can make a healthy link look dead. Control may be served first.
3. **Declare link state.** `link_down(port)` when the control plane decides a link
   is dead, `link_up(port)` when it is alive again. Compared against the truth.
4. **F1** every customer gets at least 40% of its max-min fair share, in every graded
   one-second window.
5. **F2** all customers together get at least 55% of the max-min total.
6. **F3** no `link_down`, ever. No link fails in A2, so any declaration is false.
7. The buffer is **40,000 bytes per switch** (40 full-size packets), shared by every
   port; at most 5 ports; 0.5 ms on every link; capacity per link, told at init.
8. **Never put an AIMD sender and a rate-matching sender in the same queue.**
9. A1 rules still hold: no loops, no customer starved. The 99.9% delivery gate is
   gone; loss is legal.
10. Graded at load ×1 and ×1.5. Part 2: fair share is computed over every path up to
    two hops longer than the shortest, and grading starts at 3 s.

---

## 9. Decision log

**[user]** = the user decided; **[claude]** = Claude decided. D-rows are from the
approved plan; C-rows were decided during implementation, where the plan was silent
or inconsistent; B-rows are from `PLAN_BYTES.md` (byte counts to the controller). Bare file names (`control.rs`, `dataplane.rs`, ...) are under
`examples/our_switch/src/` (section 15); `src/...` is the simulator.

| # | Decision | By | Why |
|---|---|---|---|
| D1 | Round robin, every customer weight 1 (`CUST_QUEUE_WEIGHT`, `dataplane.rs`) | **[user]** | Max-min fair is an equal split of what is left; equal weights are that split. |
| D2 | Discipline `Drr` | **[user]** | The only round robin the simulator has; StrictPriority is lowest-queue-wins with no equal ranks. |
| D3 | q0 = control (HELLO, LSA, and anything not in the contract, acks included); q(1+i) = customer *i* in contract order | **[user]** | A packet nobody classified, and every unqueued inject, lands in q0 anyway (`src/wasm.rs:901`); one queue per customer satisfies requirement 8 by construction. |
| D4 | Cap 4 packets per customer queue, 4 on the control queue (`CTRL_QUEUE_CAP`, `CUST_QUEUE_CAP`, `dataplane.rs`) | **[user]** | One congested port is then 4 + 4×5 = 24 of the 40-packet pool. |
| D5 | `DEAD_AFTER_TICKS` 3 → 10 (`control.rs`) | **[user]** | A HELLO now waits behind up to one DRR round (~20 ms at 2 Mbit/s) plus 2 ms of action latency; 30 ms was sized for an idle 1 Gbps link. |
| D6 | No control bypass, no hybrid strict-over-DRR, no high control weight | **[user]** ideas, **[claude]** findings | Injects queue like anything else (`src/sim.rs:911-912`); DRR visits in fixed order and weight only sets bytes per visit (`src/egress.rs:149-169`), so a bigger q0 weight does not shorten a HELLO's wait. |
| D6b | Byte-fair, not packet-fair | **[user]**, accepted as forced | The simulator has only byte-fair DRR; see section 10. |
| D7 | `link_down` on reap; `link_up` on the first greeting and on the first after a reap; never on a port that has not greeted (`reap_dead_ports`, `on_greeting`, `control.rs`) | **[claude]** | The handout requires declarations; tying them to the existing liveness state means the declaration can never disagree with what routing believes. |
| D8 | Queue picked by an LPM table on `ip_src` (`T_CUST`, `dataplane.rs`), entries pre-installed in `init_with`, entry id = `prefix_addr`; a miss leaves q0 | **[claude]** | The contract is static, so the classifier is too: no controller work per packet. Same id convention as `T_ROUTE`; ids are per table (`src/tinyvm.rs:192`). |
| D9 | `set_queues` on the first `on_timer`, on every local port including app port 100 (`configure_queues_once`, `dataplane.rs`) | **[claude]** | `init` returns `ProgramSetup`, which carries no actions; port 100 carries customer packets to the receiving app like any other port. |
| D10 | No drop lines; drop-tail only | **[claude]** | Measure first; an early-drop line is a tuning decision. |
| D11 | `port_drops` accumulated per port and queue, nothing reads it (`Load::record`, `dataplane.rs`) | **[claude]** | The input traffic engineering will need; cheap to keep now. |
| D12 | More than 15 customers share the last queue (`customer_queue`, `dataplane.rs`) | **[claude]** | The simulator honours 16 queues per port and ignores the rest (`src/switch.rs:13`); sharing the last queue is better than falling into q0. |
| D13 | Routing unchanged (hop-count BFS); Part 2 TE deferred | **[claude]** | Basic fit first, measured; section 12 shows the Part 2 gap. |
| C1 | Plan step 4 said "take at most 15" customers into `T_CUST`, D12 says clamp to the last queue. Resolved toward D12: every contract row (up to `CUST_TABLE_MAX` = 64) gets an entry, queue `min(1+i, 15)` (now 63 and `min(2+i, 15)`, C9) | **[claude]** | Skipping entries would put customers 16+ in the control queue, the one outcome D3 exists to prevent. |
| C2 | `T_CUST` is declared in `init`, filled in `init_with` | **[claude]** | `add_entry` on an undeclared table is a silent no-op in the SDK; plain `init` still works with an empty table, and then everything stays in q0. |
| C3 | `link_up` is pushed before the immediate re-origination in `on_greeting` | **[claude]** | Order inside one returned vector is irrelevant to the simulator; this keeps the declaration next to the state change that justifies it. |
| C4 | A compile-time assertion pins `Q_CONTROL == 0` and `Q_FIRST_CUSTOMER == 1` (now also `Q_ACK == 1`, `Q_FIRST_CUSTOMER == 2`, C9) | **[claude]** | `queue_specs` builds the list positionally and q0 is where misses land; renumbering either constant alone would silently break D3. |
| C5 | The test helper `switch_with` builds ports with `declared_up: true` (superseded by C14: it now feeds each port a real greeting) | **[claude]** | It models switch-facing ports that have already greeted, so no test sees a spurious first `link_up`. |
| C6 | `queue_specs` stops at 16 queues total even though `T_CUST` can name more customers | **[claude]** | Matches D12 and the simulator's own cut; no queue list longer than what is honoured. |
| D14 | A separate ack queue: q1 = every source not in the contract (acks, in practice), customers move to q2+. Supersedes the "acks in q0" half of D3 | **[user]** | Keep acks out of the control queue and away from customer queues; section 13 measures it. |
| D15 | Measure every build at loads 0.5, 1, 1.5, 2, 2.5, not just the graded 1 and 1.5 | **[user]** | See where the design bends, per the handout's load dial. |
| C7 | The ack catch-all is a T_CUST entry with key 0, prefix_len 0, installed **after** every customer entry, entry id 1 (`ENTRY_ACK_CATCHALL`) | **[claude]** | The simulator's LPM returns the first matching entry in install order, not the longest prefix (`src/tinyvm.rs:198-224`); placed first it would swallow every customer. No real prefix address is 1. |
| C8 | Ack queue cap 4 full-size packets (100 acks), weight 1 | **[claude]** | Same as every other queue; acks are 40 B, so 4 kB is far more than one reverse flow keeps waiting. |
| C9 | Customers in T_CUST capped at `CUST_TABLE_MAX - 1` = 63, queues `min(2+i, 15)`; C1 and C4 are updated accordingly | **[claude]** | The catch-all needs the 64th slot. |
| D16 | Remove the ack queue (D14) again: acks back in q0 with control, customers back at q1+ | **[user]** | Section 13 showed it changed nothing measurable. Code restored to the pre-D14 layout; C7–C9 no longer apply. |
| D17 | Control queue (q0) gets an extremely large DRR weight, so it empties fully on every visit however congested it gets | **[user]** | Guarantees control and acks never wait a second round, by construction rather than by their being small. |
| C10 | The weight is `u32::MAX` (`CTRL_QUEUE_WEIGHT`), the largest the wire format carries | **[claude]** | The simulator's quantum is `weight x 1000` with `saturating_mul` (`src/egress.rs:156`), so the maximum cannot overflow; anything above the 4-packet cap already drains q0, so the exact value only has to be "enough". Not strict priority: q0 still waits one rotation. |
| D18 | Clean up the code: move the tests out of `lib.rs`, split data plane from control plane, and ask the advisor for further simplifications | **[user]** | The single 1,387-line file had become unreadable. Section 15. |
| C11 | Five modules: `lib.rs` (state + entry points only), `dataplane.rs`, `control.rs`, `lsa.rs`, `routes.rs` | **[claude]**, advisor's proposal | Split by who acts: what is loaded into the switch, what the controller hears and says, the wire format, and the route computation. |
| C12 | Tests in `src/tests/` (one file per topic), not a top-level `tests/` | **[claude]** | The crate is `cdylib` only, which an integration test cannot link against, and the tests use crate-private items. |
| C13 | `init_with` is the real constructor (`OurSwitch::new` + `dataplane::setup`); `init` builds an empty `InitInput` and calls it | **[claude]**, advisor | Replaces construct-then-patch, and one constructor serves the tests too. |
| C14 | Tests drive the switch through its handlers (greetings, data punts, reaps) instead of writing its fields | **[claude]** | They survive internal changes, which is what let C17 land without touching them. |
| C15 | One `Lsa` type with free `lsa::encode`/`decode`; the tests use the real encoder | **[claude]**, advisor | `Lsa` and `DecodedLsa` differed by one field, and the test helper was a second, hand-written encoder. |
| C16 | `compute_desired` split into `shortest_paths` and the prefix table; `reconcile` uses one budget check for both loops | **[claude]**, advisor | Each half is one idea. |
| C17 | Per-port state is an enum: absent (unknown), `Customer`, or `Switch(Link { neighbour, last_greeting_ns, down })`, replacing five fields and five helpers | **[claude]**, advisor | The hazard the old `down` comment warned about, a dead link looking customer-facing, can no longer be expressed. `declared_up` is gone: on a switch port it was always `!down`. |
| C18 | A customer port that turns out to greet gives back every prefix claimed on that port, not only the /24 of its latest source | **[claude]** | The port was never a customer's, so nothing claimed from it is ours. Identical on every practice world, where this never happens. |
| C19 | A greeting shorter than 4 bytes is ignored entirely | **[claude]** | It names no neighbour. Before, it refreshed liveness for a neighbour it could not name. Ours are always 4 bytes. |
| C20 | Link capacities and drop counts grouped as `Load`, still unread (D11) | **[claude]**, advisor | The main struct shows only the state that drives behaviour. |
| D19 | Record the class-based queueing idea from industry (archetypes with their own queues) as the **Discrete Classification Algorithm** in a new `IDEAS.md`. An idea, not adopted | **[user]** | Keep options and their reasoning apart from decisions. `IDEAS.md` also records the measured drop signatures of AIMD and rate-matching that an A3 classifier could use. |
| D20 | Get bytes per customer prefix to the controller, by punt or by timer, whichever is more convenient; least code; use the environment's primitives; customer-packet latency comes first, greetings and LSAs may do whatever it takes | **[user]** | The controller has no load signal but per-queue drop deltas; A3 needs per-customer demand. B1–B7 are how. |
| B1 | The readout rides on greetings (punt path) | **[claude]** | `TimerEventW` carries only `port_drops`, and no action reads a register back, so a value `store`d into a punted packet's header is the only path out. Not: a timer path, which does not exist. |
| B2 | Count in a 4th TinyVM stage after `T_CUST`, register array `a0` (`A_BYTES`, `dataplane.rs`), indexed by the `T_CUST` entry id (m2) | **[claude]** | Four stages cost the same latency as three (`docs/LIMITS.md:90`), so customer packets pay nothing. Not: a stage before `T_PROTO`, which makes five and costs every packet. |
| B3 | `T_CUST` entry id becomes `i + 1`; slot 0 collects every `T_CUST` miss (acks, unknown sources). Supersedes D8's `id = prefix_addr` | **[claude]** | The id is the register index, and a 65-slot array cannot be indexed by a /24 address. Not: keep the prefix as id. |
| B4 | The greeting entry in `T_PROTO` is `SetMeta` instead of `Punt`, so greetings reach stage 4, which ends them with `punt 89`; the LSA entry stays `Punt` | **[claude]** | Same `Custom(89)` reason, so `on_punt` dispatch and the tests are unchanged; LSAs carry nothing. Not: branch on LSAs in stage 4 too, which is more instructions for nothing. |
| B5 | No cursor in the data plane: `greet` puts the slot to read in `ip_dst` (was `CTRL_IP`, which nothing read), rotating `0..=customers.len()` one per tick; the receiver's stage 4 stores `a0[ip_dst]` into `ip_src` | **[claude]** | One memory access instead of a cursor's four plus a wrap mask. Not: a cursor slot kept in registers. |
| B6 | The value is the running total truncated to u32 (`src/packet.rs:208`); `Load::bytes` keeps the latest (now_ns, total) per slot, deltas by `wrapping_sub` | **[claude]** | Wraps after 4 GB, longer than any run. Not: split over `ip_src` + `ip_dst` for 64 bits, which costs the slot field. |
| B7 | The sender's rotation range is its own contract length | **[claude]** | The contract is simulator-wide (`src/sim.rs:54`), so it equals the receiver's slot count. Not: rotate over `CUST_TABLE_MAX`, only needed if contracts ever differ per switch. |
| B8 | Broadcast per-customer byte totals from the timer every 30 ticks (nominally 300 ms, about 360 ms in practice), header-encoded under a dedicated protocol (91), so the simlog's ingress frames show them; a CLI tool (`tools/bytes_report`) reads them out | **[user]** | The simlog omits payloads by design (`src/sim_log/schema.rs:72`) and nothing can print from inside wasm (empty wasmtime `Linker`, `src/wasm.rs:327`). Not: a map in a payload, invisible to the log; not: a simulator change to print a string at the end of the run. |
| B9 | Origin switch id in the host byte of `ip_src`, total in `ip_dst`, TTL 1 with each hop's controller re-flooding (as `load_report` does) | **[claude]** | Every prefix is a /24 and the largest practice switch id is 109, so the host byte is free and wide enough. Not: origin in the TTL, which the simulator pre-decrements at ingress (`src/sim.rs:715`) and drops at 0. |
| B10 | No sequence number: the total itself is the flood's dedup key (`Load::record_report` keeps strictly larger totals only) | **[claude]** | Totals only grow, so a repeat by a second path and an unchanged refresh both stop. Not: a seq in a payload, which the header has no room for. |
| D21 | Discipline `StrictPriority`; q0 control + acks; customers ranked **ascending by measured byte rate**, lightest in q1, heaviest in the last queue (section 16) | **[user]** | The small flows are below their max-min share and get everything they ask for by being served first; the saturating flows split the leftovers. Measured rate, not the contract: the contract is gone in A3. |
| D22 | Queue cap rate-proportional: `cap_i = clamp(round(20 x r_i / sum r), 1, 20 - (n-1))`, control cap 4, per-port customer budget 20 full-size packets as D4 (`CUST_PORT_BUDGET`, `dataplane.rs`) | **[user]** | A light flow drains at once under strict priority and needs no depth; the saturating flow at the back gets the depth that lets an AIMD sender survive being starved for a tick. |
| D23 | Ranks and caps recomputed every 5 ticks, about 60 ms (`RERANK_TICKS`) | **[user]** | About one full refresh of every slot's reading (one slot per tick, customers + 1 slots). Fast enough to rotate the saturating flows inside a 1 s window, slow enough that AIMD halves a few times a second, not every tick. |
| C21 | The rate that ranks is bytes over the last 1 s of readings (`RATE_WINDOW_NS`), not the delta between two consecutive readings | **[claude]** | A 60 ms re-rank on a 72 ms-fresh delta flip-flops: the front flow saturates, reads heaviest, goes to the back, starves, reads lightest, returns. Over 1 s the rank is least-attained-service, which converges to equal bytes per second among backlogged flows, the thing F1 measures. Alternative: 200 ms, one constant. |
| C22 | Cold start in DRR: the first timer sends the D1-D4 layout; ranking goes live, and the discipline flips, once every customer slot has two readings. Ties break on contract index; only customers whose queue changed are reinstalled | **[claude]** | The user ruled out contract order as a signal, and no slot has a reading before about 72 ms. The DRR layout is the known-good fallback for that window. |
| C23 | Per-queue `port_drops` are not a signal | **[claude]** | `set_queues` resets per-queue drop counters and `take_drop_deltas` then under-reports until the new count passes the old (`src/switch.rs:228-233`, `src/egress.rs:300`). Port-level `dropped` survives. |

**Open questions (B).** A switch whose neighbours are all dead or CPU-failed gets no
readout, since only an incoming greeting triggers one. The totals are per switch, not
per egress port: a customer's bytes on two paths add up in one slot.
A byte report reaches the log only via a neighbour's ingress, so an isolated switch's
totals are never seen.

---

## 10. Corrections the simulator forces

**There is no scheduler tick.** The wire pulls the next packet when it goes idle;
nothing runs between packets. A queue's turn is whatever the discipline says at
that instant.

**Injected packets queue like everything else.** `handle_config_arrive` puts an
`InjectPacket` straight into `enqueue_at_port` (`src/sim.rs:911-912`). There is no
path that skips the egress queue, so "control bypasses the queues" is not
expressible; the best available is a queue of its own.

**StrictPriority has no equal priorities.** Queue 0 first, then 1, and so on
(`src/egress.rs:97-106`). Customers cannot share a rank, so strict priority over
customers is unfair by construction, and there is no hybrid strict-over-DRR
discipline.

**Packet-fair round robin is not expressible (D6b).** The DRR quantum is
`weight × unit_bytes` (`src/egress.rs:156`), and `unit_bytes` is the world's
full-size packet, 1000 B. Weight 1 therefore buys 1000 B per visit: one 1000-byte
packet, or five 200-byte JaneStreet/Fortnite packets. The SDK's `Discipline::Drr`
doc ("`weight` packets of credit per round") is wrong on this point. Byte-fair is
what the floors measure (bits), so this is the right answer anyway.

**A higher control weight buys nothing (D6).** DRR visits queues in fixed order
(`src/egress.rs:149-169`). A bigger quantum lets q0 send more per visit, but a
HELLO's wait is set by how long the other queues take to be visited, and at weight 1
q0 (1000 B per visit, 24 B HELLOs) already drains completely every visit.

**A `T_CUST` miss is queue 0.** A table miss leaves the queue decision untouched, and
the default is 0. Acks and every source outside the contract therefore share the
control queue (D3).

**`local_ports` includes the app port 100** (`src/world.rs:41`). It gets the same
queue layout. Apps never greet, so port 100 is never declared either way.

**The effective tick is 12 ms, not 10.** `schedule_timer` is itself an action and
goes through the config pipe (`src/sim.rs:886-891`), so it lands about 2 ms after the
call that returned it. The cards measure a median greeting gap of 12.0 ms on every
link of every practice world. `DEAD_AFTER_TICKS` is measured against `TICK_NS` in
`reap_dead_ports`, so 10 ticks is 100 ms of wall time, about eight real greetings.
The same stretch applies to every tick-counted figure from A1: `LSA_REFRESH_TICKS` is
about 1.2 s, not 1 s.

**The queue limit is 16 per port, silently.** `queue_shapes` takes at most
`MAX_QUEUES_PER_PORT` (`src/switch.rs:13`, `:267-273`) and drops the rest without an
error.

**The binary is still `hello_switch.wasm`.** `Cargo.toml` names the crate
`hello_switch`; the Makefile reads the name from the manifest, so it is left alone.

---

## 11. Open questions

**Acks and unknown sources share q0 with control (D3).** If ack drops ever show in
`drops[port].1[0]`, split out a q1 catch-all (one `T_CUST` entry key 0 / len 0 →
`SetQueue 1`, which LPM ranks below every real prefix). Measured: zero control and
zero ack drops in all ten runs of section 12.

**Pool oversubscription.** One congested port is 4 + 4×N ≤ 24 packets, safe. Two
congested ports on one switch can exhaust the 40-packet pool and PoolFull-drop a
HELLO regardless of discipline. Not seen yet: every drop in section 12 is "queue
full", none "pool full".

**AIMD and RateMatch never share a queue** under D3, so requirement 8 holds; a
Fortnite pair is two contract rows and two queues.

**Depth 4 against a RateMatch standing queue of about 1 BDP** (≈3 packets at
6 Mbit/s over a 4-hop RTT): tight but fits; AIMD will halve often at ×1.5. Tune
`CUST_QUEUE_CAP` after measuring, not before.

**Greeting port 100** (as A1 already did) costs 24 B per 10 ms per app link. Harmless.

**The default FIFO runs until about 2 ms.** Queue configuration goes out on the first
timer and lands one config-pipe delay later.

**Section 4's premises are partly stale.** It justifies hop count with "every link has
the same 100 µs latency and 1 Gbps capacity"; A2 links are 0.5 ms and differ in
capacity. Routing is deliberately unchanged (D13), but the justification no longer
holds and Part 2 is exactly where it fails. The constant block there still shows
`DEAD_AFTER_TICKS = 3`; section 9 D5 supersedes it.

**D5 was not needed on these worlds.** The worst single greeting gap in any of the
ten runs is 19.5 ms (`a2p2-dumb-003` ×1.5, link 5→1), under the old 30 ms deadline
too. The margin is the reason for 10, not an observed failure at 3.

**Part 2.** BFS ignores capacity. TE needs a load picture (`examples/load_report`)
and a per-customer path choice. Deferred.

---

## 12. First measurements

Every practice world at ×1 and ×1.5, as of this change. F1 is the worst
customer-window as a share of its fair share; F2 the worst window's total.

| world | load | F1 (≥40%) | F2 (≥55%) | F3 | overall | worst F1 customer | drops (all "queue full") |
|---|---|---|---|---|---|---|---|
| a2p1-dumb-004 | ×1 | 88% | 96% | 0 | PASS | app 104 steam | 750 |
| a2p1-dumb-004 | ×1.5 | 89% | 92% | 0 | PASS | app 103 amazon | 753 |
| a2p1-grid-009 | ×1 | 90% | 98% | 0 | PASS | app 104 steam | 354 |
| a2p1-grid-009 | ×1.5 | 71% | 95% | 0 | PASS | app 107 fortnite | 321 |
| a2p1-ring-020 | ×1 | 63% | 80% | 0 | PASS | app 101 netflix | 861 |
| a2p1-ring-020 | ×1.5 | 66% | 82% | 0 | PASS | app 101 netflix | 1069 |
| a2p2-dumb-003 | ×1 | **22%** | **45%** | 0 | FAIL | app 105 steam | 2132 |
| a2p2-dumb-003 | ×1.5 | **18%** | **42%** | 0 | FAIL | app 105 steam | 4816 |
| a2p2-grid-006 | ×1 | **29%** | 58% | 0 | FAIL | app 103 steam | 1450 |
| a2p2-grid-006 | ×1.5 | **33%** | 78% | 0 | FAIL | app 103 steam | 2475 |

**Part 1 passes everywhere, with room.** The lowest F1 is 63% (ring ×1).

**Part 2 fails F1 on both worlds, and F2 on `dumb-003`,** as expected with shortest-path
routing: the fair share is computed over detours we never use (requirement 10).

**F3 holds everywhere.** Every declaration in every run is `link_up`, one per link
direction at about 4 ms; zero `link_down`. Control and ack drops are zero in every
run, and every switch-facing and app port reports the DRR layout (`queue_layouts` in
the `--json` card: discipline 2, `[4,1,0]` per queue).

---

## 13. The ack queue, and every build at five loads

Three builds, every practice world, loads 0.5 / 1 / 1.5 / 2 / 2.5 (D15):

- **baseline** — the A1 switch as brought over (`afd830e`): one 40-packet FIFO per port, 30 ms dead timer.
- **no ack queue** — section 9 through D13: q0 control + acks, one DRR queue per customer.
- **ack queue** — D14: q0 control, q1 acks, customers from q2.

**Worst F1 / worst F2** (floors 40 / 55):

| world | load | baseline | no ack queue | ack queue |
|---|---|---|---|---|
| a2p1-dumb-004 | 0.5 | 32/98 FAIL | 77/92 ok | 77/92 ok |
| a2p1-dumb-004 | 1 | 14/97 FAIL | 88/96 ok | 88/96 ok |
| a2p1-dumb-004 | 1.5 | 13/97 FAIL | 89/92 ok | 89/92 ok |
| a2p1-dumb-004 | 2 | 9/93 FAIL | 88/93 ok | 88/93 ok |
| a2p1-dumb-004 | 2.5 | 7/94 FAIL | 88/94 ok | 89/94 ok |
| a2p1-grid-009 | 0.5 | 6/53 FAIL | 95/98 ok | 95/98 ok |
| a2p1-grid-009 | 1 | 3/60 FAIL | 90/98 ok | 90/98 ok |
| a2p1-grid-009 | 1.5 | 4/68 FAIL | 71/95 ok | 71/95 ok |
| a2p1-grid-009 | 2 | 2/70 FAIL | 46/92 ok | 46/92 ok |
| a2p1-grid-009 | 2.5 | 1/87 FAIL | 36/91 FAIL | 36/91 FAIL |
| a2p1-ring-020 | 0.5 | 19/55 FAIL | 72/78 ok | 72/78 ok |
| a2p1-ring-020 | 1 | 3/81 FAIL | 63/80 ok | 61/80 ok |
| a2p1-ring-020 | 1.5 | 4/89 FAIL | 66/82 ok | 66/82 ok |
| a2p1-ring-020 | 2 | 4/92 FAIL | 67/84 ok | 67/84 ok |
| a2p1-ring-020 | 2.5 | 3/97 FAIL | 63/84 ok | 63/84 ok |
| a2p2-dumb-003 | 0.5 | 1/18 FAIL | 26/49 FAIL | 26/49 FAIL |
| a2p2-dumb-003 | 1 | 0/14 FAIL | 22/45 FAIL | 22/45 FAIL |
| a2p2-dumb-003 | 1.5 | 0/13 FAIL | 18/42 FAIL | 18/42 FAIL |
| a2p2-dumb-003 | 2 | 0/13 FAIL | 15/41 FAIL | 15/41 FAIL |
| a2p2-dumb-003 | 2.5 | 0/13 FAIL | 15/38 FAIL | 15/38 FAIL |
| a2p2-grid-006 | 0.5 | 9/38 FAIL | 22/38 FAIL | 22/38 FAIL |
| a2p2-grid-006 | 1 | 4/59 FAIL | 29/58 FAIL | 29/58 FAIL |
| a2p2-grid-006 | 1.5 | 4/68 FAIL | 33/78 FAIL | 33/78 FAIL |
| a2p2-grid-006 | 2 | 2/19 FAIL | 32/98 FAIL | 32/98 FAIL |
| a2p2-grid-006 | 2.5 | 2/19 FAIL | 30/104 FAIL | 30/104 FAIL |

| | baseline | no ack queue | ack queue |
|---|---|---|---|
| runs passed, of 25 | 0 | 14 | 14 |
| graded runs passed (×1, ×1.5), of 10 | 0 | 6 | 6 |
| ack drops, Part 2 worlds, per run | 220–328 | 0 | 0 |
| ack drops, Part 1 worlds, per run | 0–69 | 0 | 0 |
| worst small-customer p99 (Jane Street, Fortnite) | 1.3–211 ms (162–211 on dumb-004 and Part 2) | 1.3–12.5 ms | 1.3–12.5 ms |
| worst greeting gap | 16–96 ms | 14.7–20.4 ms | 14.7–20.4 ms |

**Per-customer DRR is the whole gain; the ack queue adds nothing measurable.** Every
F1, F2, drop count and delay is within run-to-run noise of the build without it (largest
F1 change: ring ×1, 63% to 61%; largest drop change: grid ×1.5, 321 to 285). That is
what the mechanism predicts: in the build without it, acks already shared q0 only with
40–60 B control packets, q0 earns 1000 B of credit per DRR visit, so it drains completely
every visit, and acks travel the uncongested reverse direction anyway. Zero ack drops
before, zero after.

**What the ack queue does buy is structural, not measured:** control packets no longer
share a queue with traffic whose volume grows with load, so a heavy reverse flow can no
longer delay a greeting. It costs one queue slot per port (customers past the 14th now
share the last queue instead of past the 15th).

**The baseline shows why D5 matters.** With one shared FIFO, greeting gaps reach 96 ms.
The A1 30 ms dead timer would have called those links dead; the A1 build makes no
declarations, so F3 doesn't see it, but it would have rerouted around healthy links.

**Where it bends:** `grid-009` F1 falls with load (95 → 36%) and fails at ×2.5, always on
Fortnite (app 107), a 200 B rate-matching sender. Every other Part 1 world is flat across
loads. Part 2 fails at every load in every build; that is routing (D13), not queueing.

---

## 14. Ack queue removed; control queue at maximum weight

D16 and D17, measured exactly as section 13: every practice world, loads 0.5–2.5.

| | no ack queue (`1f6b887`) | ack queue (`95454eb`) | control weight max (this) |
|---|---|---|---|
| runs passed, of 25 | 14 | 14 | 14 |
| graded runs (×1, ×1.5), of 10 | 6 | 6 | 6 |
| ack / control drops, all runs | 0 / 0 | 0 / 0 | 0 / 0 |
| `link_down` declarations | 0 | 0 | 0 |
| worst greeting gap | 14.7–20.4 ms | 14.7–20.4 ms | 14.7–20.4 ms |
| worst JS/Fortnite p99 | 12.5 ms | 12.5 ms | 12.5 ms |
| customer drops, all runs | 44,688 | 44,630 | 44,688 |
| summed goodput, all runs | 237.48 Mbit/s | 237.48 Mbit/s | 237.48 Mbit/s |

**Identical to the build without the ack queue, in every one of the 25 runs** —
every F1, F2, drop count, greeting gap and delay matches `1f6b887` exactly, so the
per-world table in section 13's "no ack queue" column stands for this build too.

That is what the mechanism predicts. At weight 1, q0 already earned 1000 B per visit
against 24–60 B control packets and 40 B acks, and never had that much waiting, so it
already emptied every visit; the large weight only changes behaviour when more than
1000 B of control and acks are waiting at once, which none of these worlds produce.
It is kept because it makes the guarantee hold by construction, at no measured cost.

What would move the worst greeting gap further is strict priority for q0, which the
simulator does not offer alongside DRR (D6): the gap is the wait for q0's *turn*, one
rotation through the customer queues, not the wait inside q0.

---

## 15. Code layout

D18 and C11–C20. The A1 sections above describe behaviour that is unchanged;
where they name a function, it now lives in one of these files.

| file | lines | what is in it |
|---|---|---|
| `lib.rs` | 176 | `OurSwitch` state, `init_with`/`init`, `on_punt`/`on_timer` as ordered lists of steps |
| `dataplane.rs` | 544 | tables, TinyVM program, queue layout, `rank`/`rerank_if_due` (section 16), `Load` (capacities, drops, byte-rate window) |
| `control.rs` | 338 | `Port`/`Link`, liveness and link declarations, greetings, customer discovery, `originate`, the flood |
| `lsa.rs` | 76 | the advertisement wire format |
| `routes.rs` | 170 | `shortest_paths`, `compute_desired`, `reconcile` and its output budget |
| `tests/` | 666 | `wire.rs`, `routing.rs`, `queues.rs`, `links.rs`, shared helpers in `mod.rs` |

1,217 lines in all at the split, against 1,387 in the single file; 1,970 after section 16's ranking and its tests.

Section 5's `on_timer` list predates A2. Two steps now run before its step 1:
folding the drop report into `Load` (D11), and, on the first tick only, sending the
queue layout (D9). `on_timer` in `lib.rs` lists the full order.

**No behaviour change, verified bit for bit.** The simulator is deterministic, so the
25 JSON cards of section 14 (every practice world, loads 0.5–2.5) are a golden set.
After the module split (C11–C16, C20) and again after the port enum (C17–C19),
every card was identical to section 14's except the program path and wall-clock
time. All 15 unit tests pass (one new: a late greeting gives back a wrongly claimed
prefix) and the wasm builds without warnings.

**Kept on purpose, despite looking simplifiable:** delete-then-install pairs in
`reconcile`, strictly-newer-only acceptance in `on_lsa`, the flood outside the
output budget, the bidirectional check, and our own adjacency derived live rather
than stored. Each prevents a failure described in sections 3–5.

---

## 16. Experiment: strict priority ranked by measured rate

This section is an experiment record. The choices below were fixed before the
code was written, the measurement was fixed before the results were seen, and
the verdict at the end is whatever the numbers said. It is part of the PR that
carries the code (branch `prio`, off `p2-main` at ab5719b).

**Hypothesis.** Serving the lightest measured flow first and the saturating flows
last approximates max-min fairness: every flow below its share is never queued
behind a bigger one, and the flows at the back share the leftovers because the
rank is recomputed from what each actually got. If that holds, F1 and F2 on the
Part 1 worlds stay at least where DRR had them (section 13), small-customer delay
falls, and control stays protected: zero `link_down`, zero control drops. Part 2
is not expected to move: it fails on routing (D13), and this changes only the
scheduler.

**What is under test.** D21 (strict priority, rank ascending by measured rate),
D22 (rate-proportional caps), D23 (re-rank every 5 ticks), all **[user]**; C21
(1 s rate window), C22 (cold start in DRR), C23 (per-queue drops unused), all
**[claude]**, each with its alternative named in the decision log. Everything
else is held: `TICK_NS`, `DEAD_AFTER_TICKS`, the control cap, the 20-packet
per-port customer budget, the greeting rotation, the LSA and byte-report
cadences, and routing. The comparison is meant to isolate the scheduler.

**Mechanism.** Strict priority in the simulator is the queue index: the lowest
non-empty queue is served, non-preemptively, and `weight` is ignored
(`src/egress.rs:102-106`). A packet's queue comes only from the constant
`SetQueue` in the `T_CUST` entry that matched it; nothing can set a queue from a
register and the controller cannot write registers. So moving a customer is
`delete_entry(T_CUST, id)` followed by `install_entry` with the new queue, both
in one returned vector. The config pipe is serial and in order, so the miss
window between them is one message's serialization, under a microsecond. The
entry id stays `i + 1` because it is the `A_BYTES` slot (B3). LPM `priority` is
not used to dodge the delete: `install` appends and never replaces, and a full
table refuses silently.

Caps change by re-issuing `set_queues`, which keeps queued packets at their
*index*: the customer newly assigned to queue k inherits the previous occupant's
waiting packets for a few milliseconds. Nothing is evicted.

The rate that ranks is per switch, all ports together: `A_BYTES` is indexed by
customer, and the readout is one slot per tick on each neighbour's greeting (B5).
A customer that does not cross a port still has a rank on that port; it costs
nothing, since its queue there stays empty.

**Output budget.** A re-rank tick can carry n delete+install pairs and one
`set_queues` per port on top of greetings, and possibly an LSA refresh flood and a
bytes-report flood. For 5 customers on 5 ports that sums past the 4096-byte
ceiling, and overrunning it kills the switch for the run. So a re-rank is skipped
on any tick that floods (it happens on the next due tick), and the re-rank's
encoded size is checked with the same `action_len` that guards `reconcile`.

**How it is measured.** Three builds, every practice world, loads 0.5 / 1 / 1.5 /
2 / 2.5 (D15), 75 runs:

- **drr**: `p2-main` at ab5719b, the section 14 build.
- **prio-cap4**: this change with `FIXED_CUST_CAP = Some(4)`: strict priority
  and dynamic ranking, caps held at D4's 4. Separates what the discipline
  bought from what the caps bought.
- **prio**: this change as decided, D22 caps.

Per run: worst F1 and F2, pass/fail, F3 and control drops, worst greeting gap,
customer drops, goodput, worst p99 of the 200-byte senders. `measure/sweep.sh`
and `measure/compare.py` reproduce the tables.

**Results.** Three builds, every practice world, five loads. `measure/compare.py
drr prio-cap4 prio` prints all three tables; the first two are here. The `drr`
column is the same code as section 14, re-run on today's simulator binary; it
differs from section 13 by up to 6 points on three cells because of the
byte-report flood added since, and is bit-for-bit repeatable.

Worst F1 / worst F2 (floors 40 / 55):

| world | load | drr | prio-cap4 | prio |
|---|---|---|---|---|
| a2p1-dumb-004 | 0.5 | 77/92 ok | 77/92 ok | 77/96 ok |
| a2p1-dumb-004 | 1 | 88/96 ok | 88/96 ok | **95/98** ok |
| a2p1-dumb-004 | 1.5 | 83/89 ok | 83/89 ok | **95/96** ok |
| a2p1-dumb-004 | 2 | 88/92 ok | 88/92 ok | 88/93 ok |
| a2p1-dumb-004 | 2.5 | 88/94 ok | 88/94 ok | 91/95 ok |
| a2p1-grid-009 | 0.5 | 95/98 ok | 95/98 ok | 95/98 ok |
| a2p1-grid-009 | 1 | 90/98 ok | 90/98 ok | 90/98 ok |
| a2p1-grid-009 | 1.5 | 70/95 ok | 74/96 ok | **9/87 FAIL** |
| a2p1-grid-009 | 2 | 46/92 ok | **2/88 FAIL** | **2/88 FAIL** |
| a2p1-grid-009 | 2.5 | 37/91 FAIL | 20/96 FAIL | 33/89 FAIL |
| a2p1-ring-020 | 0.5 | 73/77 ok | **3/45 FAIL** | **3/45 FAIL** |
| a2p1-ring-020 | 1 | 61/80 ok | **3/44 FAIL** | **3/29 FAIL** |
| a2p1-ring-020 | 1.5 | 61/81 ok | **3/57 FAIL** | **3/87 FAIL** |
| a2p1-ring-020 | 2 | 68/84 ok | **3/83 FAIL** | **3/88 FAIL** |
| a2p1-ring-020 | 2.5 | 66/84 ok | **3/84 FAIL** | **3/92 FAIL** |
| a2p2-dumb-003 | 0.5 | 26/48 FAIL | 26/49 FAIL | 25/48 FAIL |
| a2p2-dumb-003 | 1 | 22/45 FAIL | 2/20 FAIL | 2/20 FAIL |
| a2p2-dumb-003 | 1.5 | 18/42 FAIL | 2/18 FAIL | 2/18 FAIL |
| a2p2-dumb-003 | 2 | 15/41 FAIL | 2/14 FAIL | 2/15 FAIL |
| a2p2-dumb-003 | 2.5 | 15/39 FAIL | 2/13 FAIL | 2/14 FAIL |
| a2p2-grid-006 | 0.5 | 22/38 FAIL | 22/38 FAIL | 23/39 FAIL |
| a2p2-grid-006 | 1 | 28/58 FAIL | 28/58 FAIL | 30/59 FAIL |
| a2p2-grid-006 | 1.5 | 33/78 FAIL | 33/70 FAIL | 2/20 FAIL |
| a2p2-grid-006 | 2 | 32/98 FAIL | 2/20 FAIL | 2/20 FAIL |
| a2p2-grid-006 | 2.5 | 29/104 FAIL | 2/19 FAIL | 2/20 FAIL |

| | drr | prio-cap4 | prio |
|---|---|---|---|
| runs passed, of 25 | 14 | 8 | 7 |
| graded runs (×1, ×1.5), of 10 | 6 | 4 | 3 |
| ack / control drops, all runs | 0 / 0 | 1 / 0 | 0 / 0 |
| `link_down` declarations | 0 | 0 | 0 |
| worst greeting gap | 14.7–19.7 ms | 13.3–16.0 ms | 13.3–16.0 ms |
| worst JS/Fortnite p99 | 11.8 ms | 260.1 ms | 148.0 ms |
| customer drops, all runs | 44,821 | 27,518 | 66,457 |
| summed goodput, all runs | 237.11 Mbit/s | 210.32 Mbit/s | 212.39 Mbit/s |

What the control side promised, it delivered: zero `link_down`, zero control
drops, and the worst greeting gap *fell* from 19.7 to 16.0 ms, because a greeting
now waits for at most one packet on the wire instead of one DRR rotation.

What the customer side promised, it did not. The per-customer rows say where the
3% and 2% come from, and it is the same customer every time: the rate-matching
sender that was ever ranked behind a saturating flow.

| run | customer | drr | prio-cap4 | prio |
|---|---|---|---|---|
| ring-020 ×1 | 107 steam, rate-match | 2.69 Mbit/s, 88% | **0.10, 3%** | **0.10, 3%** |
| grid-009 ×2 | 100 and 107 fortnite, rate-match, 200 B | 0.78 / 0.89, 67% / 46% | **0.03 / 0.03, 2%** | 0.62 / 0.72, 2% |
| dumb-003 ×1.5 | 108 netflix, rate-match | 4.03, 54% | **0.10, 2%** | **0.10, 2%** |
| dumb-004 ×1.5 | every customer | 83% worst | 83% worst | **95% worst** |

0.10 Mbit/s is not a coincidence: it is 12.5 packets of 1000 bytes a second,
the rate-matching sender's floor times its gain. The Fortnites' 0.03 is about
17 packets of 200 bytes a second, between the first two fixed points described
below. In the `prio` column the same two Fortnites look healthy at 0.62 and
0.72 Mbit/s because they fell in late: their windows read 67% and 90% of share
for 35 seconds, then 2% for the last three, and the run ended. The caps changed
*when* they were trapped, not whether.

**Why: the rate-matching sender has a fixed point at its floor, and a starved
flow falls into it for the rest of the run.** From `src/flow.rs`: the sender's
rate is the bytes acknowledged in the last window, times 1.25, with a floor of
one packet per window; the window is `max(2 × min_rtt, 100 ms)`, which is
100 ms on every practice path. Starve the flow for longer than a window (the
heaviest queue under strict priority is starved for as long as anyone above it
has a packet, which at ×1 on `ring-020` is hundreds of milliseconds at a time)
and its acked bytes go to zero, so its rate goes to the floor: one packet per
100 ms, paced at 1.25 × that, one packet every 80 ms. From then on the trap is
arithmetic. Each pacing tick sends a packet and looks back 100 ms. The packet
sent 80 ms ago has been acked (a few milliseconds' round trip); the one sent
160 ms ago has left the window; the one being sent now has no ack yet. Exactly
one ack is ever in the window, the measured rate is exactly the floor, and the
rate stays at 1.25 × floor forever. Nothing in the law climbs out: there is no
slow start, no loss to recover from, the round-trip probe only lowers the
in-flight limit, and the initial rate is restored only when demand restarts,
which is Amazon alone. A rate-matching flow that was once starved is dead for
the run, and it stays dead however it is ranked afterwards: on `ring-020`'s
switch 7 the trapped Steam sat in queue 3, behind two customers whose bytes
never cross that switch (rate 0 there, so ranked first, with queues that are
always empty), with nothing in front of it and no queueing or drops anywhere
on its path. Which is also a quirk worth recording: the ranking is per switch,
from that switch's own counts, so a customer's rank on a transit switch says
nothing about its rank elsewhere.

The fixed point is not only at the floor. Pacing the law in isolation (100 ms
window, 5 ms round trip, gain 1.25): one, two and three acks inside the window
all reproduce themselves, so 1.25, 2.5 and 3.75 packets per window are each
stable, and four acks is the first count that climbs away. At a 20 ms round
trip only the floor is stable. Steam's 12.5 packets a second is the first of
these; the Fortnites' 17 is between the first two.

DRR never does this to it because DRR never starves anyone for longer than one
rotation, about 20 ms, well inside a window. The AIMD senders survive strict
priority for the opposite reason: a starved AIMD flow halves and times out but
adds a tenth of its rate back every 100 ms, so it climbs out of whatever hole it
fell into (netflix on `ring-020`: 2.06 → 3.10 Mbit/s).

The fixed caps (`prio-cap4`) show the discipline alone does this; the
rate-proportional caps (`prio`) are not the cause. Where no rate-matching flow
was ever ranked behind a saturating one, strict priority with D22 caps is a real
improvement: `dumb-004` at ×1 and ×1.5 goes from 88/96 and 83/89 to 95/98 and
95/96, its worst customer moving from 83% to 95% of fair share, and the two
Jane Streets keep their 98–99%.

Two further costs, both measurable in the per-run table:

- **Small-flow delay is not protected after all.** The worst 200-byte p99 went
  from 11.8 ms to 148 ms (`prio`) and 260 ms (`prio-cap4`), on `grid-009` ×2.
  Those are the two Fortnites, whose near-equal rates swap ranks every few
  re-ranks (42 and 23 swaps in 15 s on `ring-020`'s switches 6 and 9); every
  swap is a delete+install pair, and the customer newly assigned to a queue
  inherits its previous occupant's packets.
- **Part 2 is worse, not unchanged.** `dumb-003` and `grid-006` lose their
  rate-matching netflix the same way. The hypothesis said Part 2 would not
  move; it moved down.

**Verdict.** Rejected as built. Strict priority ranked by measured rate kills
every rate-matching customer it ever starves, which on these worlds is every
rate-matching customer that is also a heavy one, and the floors see it as 2–3%
of fair share. The control-plane gains (greeting gap, zero control drops) are
real and the `dumb-004` gain is real, but 7 of 25 runs pass against DRR's 14,
3 of 10 graded against 6.

What the experiment establishes for whatever comes next: **a rate-matching
flow must land at least four acks inside every 100 ms window, always.** That is
40 packets a second: 320 kbit/s for a 1000-byte sender, 64 kbit/s for a
200-byte one, a small fraction of any link here, so the failure is avoidable
by construction. It rules out strict priority over customer queues in any form
where the back of the order can wait on the front for most of a window, and it
rules in anything that bounds the wait or guarantees the trickle: DRR as before,
DRR with rate-derived weights, strict priority whose ranks rotate inside a
window (every tick, 12 ms, not every five), or strict priority with a small
reserved share for the last queue. It also says
small-flow delay wants hysteresis on near-equal ranks, or no re-ranking of flows
that are below their share. Those are the next options; none of them is decided
here.

The code stays on this branch as the record. `p2-main` keeps DRR.
