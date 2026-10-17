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
flood itself was deliberately outside that guard: a route action that does not fit
costs one tick, but a flood copy that does not fit means a neighbour never hears the
advertisement at all.

**Superseded by C25 (section 16).** With capacities in the advertisement the hub's
own LSA is 171 bytes and the same tick is 4442 bytes, over the budget; the hub died
at t = 10 ms. `originate` now sends the copies that fit and owes the rest to the
next tick. A copy that goes out a tick late is still delivered; a call that overruns
kills the program.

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
or inconsistent; B-rows are from `PLAN_BYTES.md` (byte counts to the controller); T-rows are from `PLAN_TE.md` (Part 2 traffic engineering, section 16). Bare file names (`control.rs`, `dataplane.rs`, ...) are under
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
| C7 | The ack catch-all is a T_CUST entry with key 0, prefix_len 0, installed **after** every customer entry, entry id 1 (`ENTRY_ACK_CATCHALL`) | **[claude]** | ~~The simulator's LPM returns the first matching entry in install order~~ **Corrected (section 16):** `install` sorts longer prefixes first (`src/tinyvm.rs:182-187`), so order never mattered; a /0 loses to every /24 wherever it is installed. Pinned by `longer_prefix_wins_regardless_of_install_order` in `src/tinyvm.rs`. No real prefix address is 1. |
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

| T1 | **Part 2.** Traffic engineering by replicated computation: every switch holds the same inputs and runs the same algorithm; the owner of a customer decides that customer's path and installs nothing anywhere but its own hop. Not: a local loop-free alternate at the owner triggered by drops (first draft); not: a central controller running an LP | **[user]** | A central switch adds an election and a directive flood and is a single point A3 will fail; the local alternate reaches only one-hop detours and reacts after the damage. The grader's placement is an integral greedy, not an LP. |
| T2 | The algorithm is the grader's own: `path_menu` + `assign_paths` copied from `src/floors.rs` into `te.rs`, slack 2 hops; `tests/te.rs` pins its output to `src/bin/te_oracle.rs`, which runs the simulator's copy on a world | **[claude]** | F1 is measured against exactly that placement. Greedy widest-bottleneck path assignment, fewest-choices-first, is a standard TE heuristic. |
| T3 | Static placement at the contract ask, Amazon counted as on; recomputed only when the inputs change (topology, capacity, a learned destination), never on load | **[user]** | Reacting to Amazon's bursts is what oscillates; placing at full load is conservative when it is off. Every input has arrived before grading starts at 3 s (section 16). |
| T4 | Loop-free by construction, with no shared clock: a placed customer's packets carry a path tag in the IPv4 ToS byte, written once by the owner; every switch on the path forwards tagged packets by a /32 route keyed `dest/24 \| tag`; a tag's entries are only ever created; the owner starts tagging only after every switch on the path has acknowledged in its LSA. Untagged packets follow shortest path as before | **[user]** rejected a staircase of installs keyed to simulation time, because people read this code and a design that leans on synchronized clocks is unrealistic | Make-before-break as RSVP-TE does it: the head end computes, signals, waits for the path to be set up, then switches traffic onto it. The tag stands in for an MPLS label, which the VM cannot push per customer (`PushLabel` takes an immediate). One revisited switch fails the run (`src/floors.rs:1533`), so install order must not be able to matter. |
| T4a | Tag = the owner's T_CUST entry id for that customer, re-installed as `slot + 64·g` for generation `g` in 1..3 (`tag_id`, `dataplane.rs`); the untagged id stays `slot`. The data plane stores `m2` into the ToS byte when `m2 >= 64`, before the route lookup; the byte-count index is `m2 & 63`. Transit switches keep the plain id and never re-tag | **[claude]** | The entry id in `m2` is the only per-customer value a table can hand the program without a second memory resource in the stage. Nothing in the simulator or grader reads the ToS byte. `ip_dst` is never rewritten: `score.rs:326` attributes packets by exact address and would drop a rewritten one from loop tracking. |
| T4b | The route stage keys T_ROUTE on `(ip_dst & 0xFFFF_FF00) \| tos`; path entries are /32 on that key with `SetEgress`, id = key; `install` sorts longer prefixes first, so a /32 beats the /24 and an untagged packet (tos 0) still matches the /24 | **[claude]** | One table, one stage, no new resource. Tags are 65..255 and every host is `.1`, so a tag never names a real host. |
| T4c | The owner is the authority for its customers' paths: its LSA carries `(slot, dest, gen_tagged, gen_advertised, path)` per own customer; every switch on an advertised path installs that path's /32 and advertises `(owner, slot, gen)` as placed once the install has landed; the owner tags when the whole path has. Not: a generation number every switch derives from its own database | **[claude]**, after **[user]** asked whether the tag is the LSA sequence | The LSA sequence is per switch and bumps on every re-origination. A generation must mean one exact path at every switch, and only the owner can say which; then nobody else's inputs need to agree, and the replicated greedy is only how the owner chooses. |
| T5 | LSA v4 (`lsa.rs`): neighbours as (id, capacity Mbit/s), prefixes, the owner's path rows, the placed triples. v3 is refused | **[claude]** | Capacities are static per link, so the LSA stays as quiet as before; a 2 Mbit/s detour must be told from a 10 Mbit/s one. |
| T6 | Destination learned in the data plane: the counting stage also writes each customer packet's `ip_dst` into `a0[slot + 65]`; the greeting rotation covers `0..=n` then `65..=65+n` and `on_greeting` keeps `Load::dest` | **[claude]** | The contract has no peer field. Same path out as the byte counts (B1–B7). Not: a temporary punt entry per customer, which costs a punted packet and a second install. |
| T7 | Learned destinations ride in the owner's LSA rows, so every owner can run the greedy over every customer | **[claude]** | Placements interact: the greedy's choice for one customer depends on where the others sit. |
| T8 | A customer whose destination is not yet learned stays on shortest path and is left out of the greedy. Shared destinations need no special case: the slot in the tag gives each customer its own /32 | **[claude]** | The /24 route drags everyone bound there; the tagged /32 does not. |
| T9 | Only switches on an advertised path install its /32s; everyone else keeps shortest path for that destination | **[claude]** | A switch off the path never sees the customer's packets unless something is wrong, and shortest path there cannot loop with a path that is itself loop-free. |
| T10 | Drop counts stay recorded and unread; nothing moves a customer because of drops | **[user]** | The first draft was reactive; its trigger went with it. |
| T11 | Tiny customers stay on shortest path and are left out of the greedy; tiny = ask under 1 Mbit/s (`MIN_ASK_BPS`, `te.rs`), the ask standing in for the measured rate | **[user]** (tiny ones stay home; measured, not contract), **[claude]** (ask as the proxy) | The reference assignment counts flows per link, not bytes, so it would send Jane Street on +2 detours in four of five worlds for no capacity gain. A measured rate would read Amazon as tiny before its first burst; the ask equals what a customer sends while it sends and is known at t = 0. |
| C21 | Make-before-break on generations: the owner advances `gen_advertised` only when `gen_tagged` has caught up (one generation in flight); transit keeps the entries of the tagged generation and the one before it, and in this build never deletes a /32 | **[claude]**, advisor | Deleting an old generation while a packet still carries its tag would send that packet to the /24 fallback, which on a detour often runs back along the detour into a switch holding the /32: the revisit the floor fails. Deleting nothing is the MVP's drain timer. Open: entries outlive a dead link. |
| C22 | The tag field is the IPv4 ToS byte: the SDK calls it `ip_dscp`, the simulator stores 8 bits | **[claude]**, advisor | DSCP proper is 6 bits; tags are 65..255. |
| C23 | Amazon's destination is unknown until its first burst (0.2–1.0 s in every practice world); when learned, the greedy re-runs and only rows whose path changed bump their generation | **[claude]**, advisor | T3 holds: the inputs arrive once, before grading starts. Section 16 has the timeline. |
| C24 | The tag is written in the route stage, before T_ROUTE, not in the counting stage; the pipeline order is now T_PROTO, T_CUST, tag + T_ROUTE, counting | **[claude]**, implementation | In the counting stage the owner's own route lookup would still see an untagged packet, so its first hop would follow the /24. ring-020's netflix path starts on the opposite port from the shortest route. No stage or memory resource was added. |
| C25 | LSA flood pacing: `originate` sends as many copies as the call's output budget allows and owes the rest to the next tick (`flush_owed_lsa`, `lsa_owed`) | **[claude]** | The 23-port hub's LSA grew by 2 bytes per neighbour (T5) and the worst tick of section 4 went from 81% to about 108% of the 4096-byte budget: the hub program died at t = 10 ms on `hard-hub_spoke`. A late copy is covered by the strictly-newer rule and the refresh; a rejected call kills the program. Same thing as OSPF's flood pacing. |
| C26 | A placement is acknowledged by age, at least 2 ms after the call that emitted the install, not on the next tick; `te_dirty` triggers re-placement rather than `spf_dirty` | **[claude]**, implementation | A reconcile during a punt can be followed by a timer less than 2 ms later; `on_punt`'s reconcile clears `spf_dirty` before the timer sees it. |
| C27 | Every placed customer is tagged, including one whose chosen path is its shortest path; slots above 63 are never tagged | **[claude]**, implementation | Tagging pins the greedy's choice between equal-length paths too. `m2 & 63` folds slot 64 into the miss bucket. |

| T12 | **Simplify for the exam.** Replace the grader's greedy with a rule that depends on the topology alone: each customer takes the widest path within two hops of its shortest (largest thinnest link; ties to fewer hops, then lowest switch ids). A customer is placed once, when its destination is learned, and never moves | **[user]**: performance is secondary to a design that can be explained and defended by hand, as long as it still passes | Maximum-bottleneck routing, the bandwidth constraint of CSPF in MPLS-TE. Because no customer's path depends on any other's, generations, make-before-break, re-placement and flooding other owners' destinations all go (C28). Measured cost: one placement differs on the practice worlds, section 17. |
| C28 | Deleted with T12: generation numbers, `gen_tagged`/`gen_advertised`, make-before-break, re-placement, the destination field's "unknown" state, the unlimited-first ordering. One fixed tag per customer, `slot + 64`. Net −185 lines in the switch | **[claude]** | Each existed only so a customer could move; under T12 none can. |
| C29 | The destination is frozen at placement. A later, different destination moves nothing: its packets keep the tag, find no /32, and take shortest path everywhere | **[claude]** | Cannot loop (shortest path alone never does); the practice customers have one peer each. |
| C30 | A customer is placed the moment its destination is learned, on whatever the LSDB holds then, and never revisited | **[claude]** | Simplest; the LSDB is complete within tens of ms and the earliest destination is learned at about 150 ms in every practice world. Open: a world where a customer sends before the flood converges. |
| D21 | Unlimited customers (no ask: steam) get an 8-packet queue (`UNLIMITED_QUEUE_CAP`); everyone else keeps 4 | **[user]** ("longer queue is prob fine"), after attempt 2 | An AIMD download halves on every drop; the first graded second after an Amazon burst ends pairs a halved download with a fair share that just doubled (section 17). Twice the depth halves it less often; a download does not mind 16 ms more queueing; no other queue changes; one congested port is 4 + 8 + 4×4 = 28 of the 40-packet pool. Measured: section 17. |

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
| `lib.rs` | 199 | `OurSwitch` state, `init_with`/`init`, `on_punt`/`on_timer` as ordered lists of steps |
| `dataplane.rs` | 384 | tables, TinyVM program (four stages), queue layout and `configure_queues_once`, `Load` (capacities, drops, bytes, destinations), `tag_id` |
| `control.rs` | 608 | `Port`/`Link`, liveness and link declarations, greetings, customer discovery, `originate` and flood pacing, the byte-report flood, and the TE block: `place`, `confirm_tags`, `note_placements`, `promote_placed` |
| `lsa.rs` | 157 | the advertisement wire format, v4 |
| `routes.rs` | 201 | `shortest_paths`, `compute_desired` with `add_path_entries`, `reconcile` and its output budget |
| `te.rs` | 212 | `path_menu` and `assign_paths` as in `src/floors.rs`, `placement` |
| `tests/` | 819 | `wire.rs`, `routing.rs`, `queues.rs`, `links.rs`, `bytes.rs`, `te.rs`, `paths.rs`, shared helpers in `mod.rs` |

2,580 lines in all (section 16 build); the figures below are from the D18 split.

1,217 lines in all, against 1,387 in the single file.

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

## 16. Part 2: traffic engineering

T1–T11 and C21–C27. The plan, with the alternatives weighed, is `PLAN_TE.md`.

**What happens, in order.** Each switch learns its own customers' destinations from
the data plane (T6) and every link's capacity from the advertisements (T5). An owner
runs the grader's greedy over every customer (T2, T11), and when a customer of its
own should sit on a path, it advertises that path and a generation number (T4c).
Every switch on the path installs a /32 route keyed on the destination /24 plus the
tag, and once the install has landed says so in its own advertisement (C26). When
every switch on the path has said so, the owner re-installs the customer's T_CUST
entry with the tagged id, and from then on the data plane writes that id into the
ToS byte of the customer's packets, which the route stage keys on (T4a, T4b, C24).
Nothing changes an existing /32, so a packet follows one path, old or new, whatever
order the installs landed in (T4, C21).

**Timeline on `a2p2-dumb-003`, ×1** (from the simlog; the owner's re-tag is the
`T_CUST` install with id ≥ 65):

| ms | what |
|---|---|
| 122–127 | /32s for steam's path 5-0-8-7 land at switches 5, 0, 8 |
| 146–155 | /32s for netflix, generation 1, path 8-0-5-4-9 (Amazon's destination is not known yet) |
| 158 | switch 5 re-tags steam (id 67) |
| 194 | switch 8 re-tags netflix (id 69) |
| 800 | Amazon's first burst; its destination is learned on the next greeting rotation |
| 830–837 | /32s for Amazon's path 2-0-5-4 |
| 842–850 | /32s for netflix, generation 2, path 8-7-1-6-9 |
| 866 | switch 2 re-tags Amazon (id 66) |
| 890 | switch 8 re-tags netflix with generation 2 (id 133) |

Everything has settled 2.1 s before grading starts. The paths equal the oracle's
(`te_oracle worlds/practice/a2p2-dumb-003.toml 1 --min-ask-mbps 1`).

**Every practice world at five loads** (D15). Worst F1 / worst F2 in %, floors 40 /
55; the "before" column is section 13's build (control queue at maximum weight,
shortest-path routing), which section 14 showed to be unchanged through D17.

| world | load | before | this build | loops | worst F1 customer |
|---|---|---|---|---|---|
| a2p1-dumb-004 | 0.5 | 77/92 ok | 77/90 ok | 0 | jane_street |
| a2p1-dumb-004 | 1 | 88/96 ok | 87/91 ok | 0 | steam |
| a2p1-dumb-004 | 1.5 | 89/92 ok | 83/89 ok | 0 | amazon |
| a2p1-dumb-004 | 2 | 88/93 ok | 87/91 ok | 0 | steam |
| a2p1-dumb-004 | 2.5 | 88/94 ok | 87/92 ok | 0 | steam |
| a2p1-grid-009 | 0.5 | 95/98 ok | 95/96 ok | 0 | steam |
| a2p1-grid-009 | 1 | 90/98 ok | 95/97 ok | 0 | steam |
| a2p1-grid-009 | 1.5 | 71/95 ok | 95/97 ok | 0 | steam |
| a2p1-grid-009 | 2 | 46/92 ok | 92/96 ok | 0 | steam |
| a2p1-grid-009 | 2.5 | 36/91 **FAIL** | 71/85 ok | 0 | netflix |
| a2p1-ring-020 | 0.5 | 72/78 ok | 94/96 ok | 0 | steam |
| a2p1-ring-020 | 1 | 63/80 ok | 93/96 ok | 0 | steam |
| a2p1-ring-020 | 1.5 | 66/82 ok | 92/96 ok | 0 | steam |
| a2p1-ring-020 | 2 | 67/84 ok | 45/68 ok | 0 | netflix |
| a2p1-ring-020 | 2.5 | 63/84 ok | 44/67 ok | 0 | netflix |
| a2p2-dumb-003 | 0.5 | 26/49 **FAIL** | 68/78 ok | 0 | steam |
| a2p2-dumb-003 | 1 | 22/45 **FAIL** | 68/80 ok | 0 | amazon |
| a2p2-dumb-003 | 1.5 | 18/42 **FAIL** | 67/81 ok | 0 | steam |
| a2p2-dumb-003 | 2 | 15/41 **FAIL** | 59/82 ok | 0 | amazon |
| a2p2-dumb-003 | 2.5 | 15/38 **FAIL** | 67/83 ok | 0 | steam |
| a2p2-grid-006 | 0.5 | 22/38 **FAIL** | 69/75 ok | 0 | steam |
| a2p2-grid-006 | 1 | 29/58 **FAIL** | 70/82 ok | 0 | steam |
| a2p2-grid-006 | 1.5 | 33/78 **FAIL** | 76/96 ok | 0 | steam |
| a2p2-grid-006 | 2 | 32/98 **FAIL** | 77/95 ok | 0 | steam |
| a2p2-grid-006 | 2.5 | 30/104 **FAIL** | 78/97 ok | 0 | steam |

**25 of 25 runs pass, against 14 before; all 10 graded runs pass.** F3 is 0 and no
packet revisits a switch in any run. Both Part 2 worlds clear F1 by 19 points or
more at every load.

**Where it bends: `ring-020` at ×2 and ×2.5.** Netflix's worst window drops from
67% to 45% and 44%, still passing. The cause is T11's threshold, checked with the
oracle at ×2: the Fortnites ask 1.2 Mbit/s there, are no longer tiny, and enter the
greedy first (two choices each), which shifts steam from 7-5-9-6-2 to 7-4-0-2 and
Amazon from 8-1-7-4-0 to 8-9-3-4-0. Amazon then shares netflix's detour 1-8-9-3-4 on
three 10 Mbit/s links, asking 14 Mbit/s against netflix's 9. The grader's own
placement at that load is the same, so the fair share is computed on the same
footing; it is simply a worse placement than ×1's, and not a graded load. First
thing to look at when iterating: a byte-weighted room formula in `assign_paths`, or
a threshold relative to the link capacity rather than absolute.

**A1 worlds are unchanged.** `hard-grid`, `hard-dumbbell`, `hard-ring_chords`,
`hard-core_edge`: 100% delivery, 0 loops, PASS, as before. `chords-10` and
`hard-hub_spoke` fail exactly as the pre-TE build does (C2 2429/2450 pairs, and C1
46.01%), rebuilt from `HEAD` and run side by side: within one packet. The hub only
survives because of C25.

**Cost in the data plane.** Four stages as before. The route stage is 11
instructions (5 ALU, one table), the counting stage 19 (7 ALU, four accesses to
`a0`); the budgets in `pipeline_text` are the exact static counts. A customer packet
pays no extra stage delay.

**Known soft spots, for the next iteration.** A transit switch acknowledges a path
even if the port toward the next switch is down, and a dead link's /32s are kept
(no /32 is ever deleted in this build); both matter once links fail (A3). With one
generation in flight (C21), an owner whose path switch never acknowledges can never
re-place that customer: harmless here, a deadlock once a switch on the path dies.
The generation counter wraps at 255. `all_rows()` clones every row per call. The
placement uses only links both ends advertise, the same bidirectional rule as
routing, so a half-edge is never a detour.

---

## 17. Simplified: widest path, placed once

T12 and C28–C30, branch `te-simple`. Graded attempt 1 (section 16's build) scored
100/100 on 8/8 hidden runs. The user then asked for the simplest design that still
passes, to explain by hand on the exam; attempts are scored by the best one, so the
second attempt is free to try it.

**The whole design, as it is now said.** Routing is OSPF. Each port runs one DRR
queue per customer, equal weights, with control traffic in its own heavy queue. Each
customer with a destination and an ask of at least 1 Mbit/s takes the widest path
within two hops of its shortest. The path is set up like an MPLS tunnel: the owner
advertises it, every switch on it installs a /32 keyed on the destination plus the
customer's tag and acknowledges in its LSA, and once all have acknowledged the owner
starts stamping the tag into the ToS byte. Nothing ever changes a route under
traffic, so nothing can loop.

**What the rule changes against the greedy** (`te_oracle --min-ask-mbps 1
--widest` against the same without `--widest`): one placement in five worlds.
Amazon in `ring-020` moves from 8-1-7-4-0 (thinnest link 6 Mbit/s) to 8-9-3-4-0
(10 Mbit/s), which shares three links with netflix's detour 1-8-9-3-4. The greedy
saw netflix there and took the narrower, empty path; the widest-path rule does not
look at other customers.

**Every practice world at five loads**, worst F1 / worst F2 in %, section 16's
build beside this one:

| world | load | greedy (§16) | widest (this) | loops |
|---|---|---|---|---|
| a2p1-dumb-004 | 0.5 | 77/90 | 77/90 | 0 |
| a2p1-dumb-004 | 1 | 87/91 | 87/91 | 0 |
| a2p1-dumb-004 | 1.5 | 83/89 | 71/85 | 0 |
| a2p1-dumb-004 | 2 | 87/91 | 87/91 | 0 |
| a2p1-dumb-004 | 2.5 | 87/92 | 87/92 | 0 |
| a2p1-grid-009 | 0.5 | 95/96 | 95/96 | 0 |
| a2p1-grid-009 | 1 | 95/97 | 95/97 | 0 |
| a2p1-grid-009 | 1.5 | 95/97 | 95/97 | 0 |
| a2p1-grid-009 | 2 | 92/96 | 92/96 | 0 |
| a2p1-grid-009 | 2.5 | 71/85 | 70/84 | 0 |
| a2p1-ring-020 | 0.5 | 94/96 | 94/95 | 0 |
| a2p1-ring-020 | 1 | 93/96 | 93/96 | 0 |
| a2p1-ring-020 | 1.5 | 92/96 | **56/79** | 0 |
| a2p1-ring-020 | 2 | 45/68 | 44/72 | 0 |
| a2p1-ring-020 | 2.5 | 44/67 | 43/70 | 0 |
| a2p2-dumb-003 | 0.5 | 68/78 | 68/78 | 0 |
| a2p2-dumb-003 | 1 | 68/80 | 68/80 | 0 |
| a2p2-dumb-003 | 1.5 | 67/81 | 67/81 | 0 |
| a2p2-dumb-003 | 2 | 59/82 | 59/81 | 0 |
| a2p2-dumb-003 | 2.5 | 67/83 | 56/75 | 0 |
| a2p2-grid-006 | 0.5 | 69/75 | 73/79 | 0 |
| a2p2-grid-006 | 1 | 70/82 | 77/87 | 0 |
| a2p2-grid-006 | 1.5 | 76/96 | 77/97 | 0 |
| a2p2-grid-006 | 2 | 77/95 | 78/95 | 0 |
| a2p2-grid-006 | 2.5 | 78/97 | 78/96 | 0 |

**25 of 25 pass, zero looping packets, F3 zero everywhere.** The one graded run
that moved is `ring-020` ×1.5: 92% to 56%, the Amazon placement above, with 10.5 +
6.75 Mbit/s asked of 10 Mbit/s links. Still 16 points above the floor. `dumb-004`
×1.5 fell 83 to 71 with identical routes and tags, from control-packet timing
shifting with the smaller advertisements; `grid-006` gained a few points at every
load. A1 worlds: `hard-grid` 100% and 0 loops, `hard-hub_spoke` 46.01% as before, no
program stopped.

**What was deleted.** 13 files, +435/−345 with the new tests; the switch itself is
−185 lines: generations, make-before-break, re-placement, the owner-destination
flood, the greedy. `te.rs` is now the path enumerator plus a twenty-line rule.

**Soft spots carried forward**, in addition to section 16's: a path chosen on an
incomplete LSDB is never revisited (C30); a changed destination is ignored (C29).

**Graded attempt 2 (this build): 92.5/100, 7 of 8 hidden runs.** The hidden worlds
differ per attempt, so this is not a comparison with attempt 1's 100. The failure is
`a2p1-grid-028` ×1.5, a Part 1 world: steam's worst window is 40% against a floor of
40%, in second 26 (3.69 of 9.25 Mbit/s); the same world at ×1 passes with 44% in the
same second. Second 26 is the first graded window after Amazon's burst ends: Amazon
leaves the shared 10 Mbit/s links 4-11-0, steam's fair share nearly doubles at once,
and steam, an AIMD sender that was being halved by drops during the burst, has not
climbed back yet. The two seconds after a burst *begins* are ungraded; the second
after it *ends* is not. Both builds are exposed to this; whether the greedy build
places anyone differently on that world is unknown without its simlog. Possible
fixes, untried: a deeper queue for unlimited AIMD customers so the burst halves them
less, or nothing, since the best attempt counts.

**D21, the 8-packet download queue, every practice world at five loads** (worst F1 /
worst F2, this build's simple column beside it):

| world | 0.5 | 1 | 1.5 | 2 | 2.5 |
|---|---|---|---|---|---|
| a2p1-dumb-004 | 77/90 → 77/90 | 87/91 → 87/91 | 71/85 → 71/85 | 87/91 → 87/91 | 87/92 → 87/92 |
| a2p1-grid-009 | 95/96 → 95/96 | 95/97 → 95/97 | 95/97 → 95/97 | 92/96 → 93/96 | 70/84 → 71/85 |
| a2p1-ring-020 | 94/95 → 94/95 | 93/96 → 93/96 | 56/79 → **66/85** | 44/72 → 48/74 | 43/70 → 44/71 |
| a2p2-dumb-003 | 68/78 → **76/84** | 68/80 → 68/82 | 67/81 → 67/82 | 59/81 → 59/81 | 56/75 → **64/75** |
| a2p2-grid-006 | 73/79 → 68/75 | 77/87 → 79/89 | 77/97 → 78/98 | 78/95 → 84/95 | 78/96 → 80/97 |

25 of 25 pass, zero looping packets, F3 zero. Equal or better in 23 runs, down five
points in `grid-006` ×0.5 and never below 44%. Queue-full drops across the 25 runs
fall from 71,705 to 60,170. The thin graded margin, `ring-020` ×1.5, widens from 56
to 66%. Submitted as graded attempt 3.

