# Traffic engineering: every switch places every customer the way the grader does

Status: **implemented 2026-10-14**; decisions and measurements are in DESIGN.md
sections 9 and 16, which supersede this file where they differ. Plan agreed (**[user]**: replicated computation, not local alternates,
not a central controller, not an LP; nothing may rely on a shared clock; every
mechanism must be one a real network could run, since people read the code). Rows marked T-n are the
decisions to log in DESIGN.md section 9 once implemented.

## Context

Part 2 fails F1 on `a2p2-dumb-003` and `a2p2-grid-006` (DESIGN.md section 12)
because every customer rides its hop-count shortest path, while the grader's
fair share is computed as if the routing had been done well: each customer may
use any simple path at most `detour_hops` (2 in both worlds) longer than its
shortest (`path_menu`, `src/floors.rs:639`), and paths are handed out greedily
(`assign_paths`, `src/floors.rs:599`): fewest menu choices first, then
unlimited demand (steam), then largest ask, then index; each takes the path
whose thinnest link, divided by one plus the flows already on it, leaves the
most, ties to the earlier (shorter) path. Only customers sending throughout a
window enter that window's computation (`src/floors.rs:1281-1297`), so
Amazon-off windows are judged without Amazon.

That greedy is the target. A switch that runs the same function on the same
inputs forwards the way the grader assumes, and F1 is measured against exactly
that. No LP: the grader's answer is integral and its order is fixed.

Every switch already holds, or can cheaply hold, every input:

| Input | Where it is today | Change |
|---|---|---|
| Topology | LSDB, neighbour ids (`lsa.rs`) | none |
| Link capacities | own ports only (`port_capacity_bps`) | LSA v4 carries capacity per neighbour |
| Customer list, ask, cca | contract at init (`CustomerW`) | none |
| Customer's switch | LSA prefixes name the origin of each prefix | none |
| Customer's destination | nowhere; contract has no peer | learned in the data plane, read out on greetings |

Two hard constraints:

- **One revisited switch fails the run** (`src/floors.rs:1016-1018`, floor at
  `:1533`, zero tolerance, counted from t = 0). Route changes at several
  switches must land in an order that can never send a packet back.
- **One memory resource per TinyVM stage** (`src/tinyvm.rs:423`). Stage 4
  owns `a0`; the destination goes into a second slot range of `a0`.

## Decisions

| # | Decision | By | Why / alternative not taken |
|---|---|---|---|
| T1 | Replicated computation: every switch runs the grader's greedy on its LSDB and the contract and installs its own hop of each customer's path | **[user]** | A central switch adds an election and a directive flood and dies in A3. A local alternate at the owner only reaches one-hop detours and reacts after the damage. |
| T2 | The algorithm is `path_menu` + `assign_paths` copied from `src/floors.rs`, with the same order and tie rules; `detour_hops` = 2 as a constant | **[claude]** | Mirroring the grader is the whole point; any "improvement" is measured against the grader's own placement anyway. The switch crate is a cdylib on the SDK only, so the functions are copied, and a test pins them against the simulator's copy via the oracle (step 0). |
| T3 | Static placement at full ask: every customer with an ask, Amazon on; steam unlimited. Recomputed only when the LSDB changes (topology, prefix, capacity), never on load | **[user]**, from the earlier discussion | Reacting to Amazon's bursts is what oscillates. Placing at full load is conservative when Amazon is off. The grader's Amazon-off windows judge others without Amazon, which only loosens their share. Measure; revisit if an off-window fails. |
| T4 | Loop-free by construction, no clock: a placed customer's packets carry a **path tag** in `ip_dscp`, set once by the owner, and every switch on the path forwards tagged packets by a /32 entry keyed on `dest/24 | tag`. A tag's entries are only ever created, never changed; the owner starts tagging only after every switch on the path has advertised (in its LSA) that its entries for that placement generation have landed. Untagged packets keep today's shortest path | **[user]** rejected the shared-clock staircase: people read this code, and a design that leans on synchronized simulator clocks is unrealistic. The replacement is how real networks do it: the head end computes a path, signals it, transit installs and acknowledges, and only then is traffic switched onto it (RSVP-TE), with the tag standing in for an MPLS label the VM cannot push per customer | A packet follows one path, old or new, each a simple path: no mixing, no revisit, however the installs are ordered. The LSA is the acknowledgement, and it is already flooded on change. The fallback for a tagged packet whose /32 is missing is the /24 shortest path, which can mix; it cannot happen by construction and is noted as the A3 exposure. |
| T4a | Tag = the owner's T_CUST entry id for that customer, re-installed as `slot + 64 * g`, `g` in 1..3 the placement generation mod 3; untagged id stays `slot` (< 64). Stage 4 does `store ip_dscp, m2` when `m2 >= 64`; the byte-count index becomes `m2 & 63`. Transit switches keep the id `slot`, so they never re-tag | **[claude]** | The only per-customer value a table can hand stage 4 without a second resource is the entry id already in `m2`. Nothing in `src/` or the grader reads DSCP (grep 2026-10-14). `ip_dst` is untouched, which matters: `score.rs:326` attributes packets by exact first-host address and would drop a rewritten one from loop tracking. |
| T4b | Stage 2 looks up `(ip_dst & 0xFFFF_FF00) | ip_dscp` instead of `ip_dst`: 2 loads, 3 ALU ops more. Path entries are `/32` on that key with `SetEgress`; `install` sorts longer prefixes first (`src/tinyvm.rs:182-187`), so a /32 beats the /24 and an untagged packet (dscp 0) still matches the /24 | **[claude]** | One table, one stage, no new resource. A tag never collides with a real host: ids are 65..255 and every host is `.1`. |
| T4c | The owner is the authority for its customers' paths. Its LSA v4 carries, per owned customer, `(slot, gen, path as switch ids)`; `gen` is a per-customer counter the owner bumps on each path change. Every switch on an advertised path installs that path's /32 for `slot + 64 * (gen mod 3)` and advertises `(owner, slot, gen)` as placed. The owner tags once every switch on the path has done so. Entries two generations back are deleted | **[claude]**, after **[user]** asked whether the tag is the LSA generation | It is not: the LSA sequence is per switch and bumps on every re-origination. A generation must mean one exact path at every switch, and only the owner can say which. Replicated greedy is then how the owner chooses, and nobody else's inputs need to agree. |
| C21 | Make-before-break on generations: the owner's LSA row carries `gen_tagged` and `gen_advertised`; transit keeps the entries of every generation the owner still names, and holds the previous one for a 1 s drain after `gen_tagged` advances; the owner advertises a new generation only after the tagged one has caught up and drained. Generations are therefore serial and mod 3 is plenty | **[claude]**, advisor | Deleting `g - 2` on install could strand a packet still tagged `g` when destinations trickle in and the row advances twice before confirmation; on a detour the /24 fallback often runs back along the detour into a switch holding the /32, which is the revisit the floor fails. Same as RSVP-TE's make-before-break reroute. |
| C22 | The tag field is the IPv4 ToS byte (`ip_dscp` in the SDK, 8 bits as the simulator stores it), named so in comments | **[claude]**, advisor | DSCP proper is 6 bits; tags are 65..255. |
| C23 | Amazon's destination is unknown until its first burst, which starts at 0.2-1.0 s in every practice world; the greedy re-runs when it is learned (one greeting rotation ~150 ms, then an LSA round trip), and only rows whose path changed bump `gen` | **[claude]**, advisor | Static placement (T3) still holds: the inputs arrive once, before grading starts at 3 s. |
| C24 | `/32` path entries use id = key; `te_oracle --min-ask-mbps 1` excludes tiny customers so its output is the switch test's expected value | **[claude]**, advisor | The /24's id has a zero low byte, so no collision; the oracle must apply T11 or the per-link flow counts differ. |
| T5 | LSA v4: the neighbour list becomes (id u32, capacity_mbps u16). Decoder refuses v3 | **[claude]** | Capacities are static per link, so the LSA stays as quiet as today. Both directions of a link have one capacity (`src/floors.rs:901-905`). |
| T6 | Destination learned in stage 4: `a0[slot + 65] = ip_dst` for every customer packet; `greet()` rotates over `2 * (customers + 1)` slots; `on_greeting` keeps `Load::dest[slot]`. Stage becomes `alu=6 mem=4` | **[claude]** | The pattern B1-B7 already carries bytes this way. Alternative, a temporary punt entry per customer, costs a punted packet and a second install. |
| T7 | Destinations are flooded with the LSA: v4 also carries (customer prefix, learned dest prefix) pairs for the switch's own customers | **[claude]** | Every owner runs the greedy over every customer, since placements interact, so every owner needs every destination. Rides the existing flood and dedup. |
| T8 | A customer whose destination is unknown yet stays on shortest path and is left out of the greedy until it is learned. Shared destinations are fine: the slot in the tag gives each customer its own /32 | **[claude]** | The /24 route drags everyone bound there; the tagged /32 does not. |
| T9 | Only switches on an advertised path install its /32s; every other switch keeps shortest path for that destination | **[claude]** | A switch off the path never sees the customer's packets unless something is wrong, and shortest path there cannot loop with a path that is itself loop-free. |
| T10 | Drop counts stay recorded, unread. No drop-triggered moves | **[user]** | The plan before this one was reactive; its trigger is gone with it. |
| T11 | Tiny customers stay on their shortest path and are left out of the greedy. Tiny = sends under 1 Mbit/s. The contract ask is the proxy for the measured rate: it equals what a customer sends while it is sending, is known at t = 0, and does not misread a bursty customer in an off period as tiny | **[user]** (tiny ones stay home; measured, not contract), **[claude]** (ask as the proxy) | The reference assignment counts flows per link, not bytes, so it would send Jane Street on +2 detours in four of five worlds for no capacity gain. A measured rate would classify Amazon as tiny before its first burst. |

## Oracle output (step 0, done 2026-10-14)

`cargo run --bin te_oracle -- <world> [load]`. The grader's placement at load
1 (identical at 1.5 except the asks):

| world | moves off shortest path |
|---|---|
| a2p1-dumb-004 | steam 4-5-2-1 (+1) |
| a2p1-grid-009 | both fortnites +2, steam +2 |
| a2p1-ring-020 | netflix +2 |
| a2p2-dumb-003 | steam 5-0-8-7 (+1), fortnites +2 and +1; amazon stays on the 6 Mbit/s link, netflix takes the 10 Mbit/s tie 8-7-1-6-9 |
| a2p2-grid-006 | steam 3-0-8-2-6-7 (+2), jane_street +2; both amazons and netflix on shortest paths over 10 Mbit/s links |

Largest menu is 11 paths (amazon in ring-020); enumeration cost is negligible.

## Steps

0. **Oracle** (simulator crate, `src/bin/te_oracle.rs`): for a world, print each
   customer's switch, destination switch, menu size, and the path
   `assign_paths` picks at load 1 and 1.5, using the simulator's own functions.
   Run on all five practice worlds. This is the expected output of the
   switch's copy (step 3 test) and the place to see whether the two failing
   worlds are fixable at all under the grader's own rule.
1. **`dataplane.rs`**: `A_BYTES` size `2 * (CUST_TABLE_MAX + 1)`. Stage 2 keys
   T_ROUTE on `(ip_dst & 0xFFFF_FF00) | ip_dscp`. Stage 4, customer branch:
   `slot = m2 & 63` for the byte count; `a0[slot + 65] = ip_dst & 0xFFFF_FF00`;
   `if 63 < m2 { store ip_dscp, m2 }`. About 12 ALU ops, mem=4, well under the
   64-instruction stage limit (`src/tinyvm.rs:314`). `Load::dest:
   BTreeMap<u32, u32>` (slot -> dest /24).
2. **`lsa.rs`**: version 4, neighbours as (id, capacity_mbps), plus a
   destination list `(customer prefix u32, dest prefix u32)`. `control.rs`:
   `greet()` over the doubled range; `on_greeting` fills `Load::dest`; a new
   or changed dest marks the LSA dirty.
3. **`te.rs`** (new): `path_menu`, `assign_paths`, and `placement(&self) ->
   BTreeMap<slot, Vec<switch_id>>` over the LSDB + contract. The owner keeps
   only its own customers' rows, bumps `gen` when a row changes, and puts
   them in its LSA. Unit tests
   pin the two functions against the oracle's output for the dumbbell.
4. **`routes.rs`**: `compute_desired` adds, for every path advertised in the
   LSDB that passes this switch, a /32 entry `dest/24 | (slot + 64 g)` -> port to the next
   switch, for the current generation and the one before. The /24 shortest
   routes stay as they are. The owner re-installs its T_CUST entry with id
   `slot + 64 (g mod 3)` once every switch on the path advertises `(me, slot, g)`
   as placed.
   `reconcile` learns to diff T_CUST ids as well as T_ROUTE.
5. **`lib.rs` `on_timer`**: after the landing tick, add the placed `(owner, slot,
   gen)` triples to the LSA and mark it dirty; recompute the placement when the LSDB changes; re-check each
   owned customer's confirmation and flip its tag when it arrives.
6. **Tests** (`src/tests/te.rs`): placement equals the oracle on dumb-003; a /32
   installed after a /24 wins the lookup (and DESIGN C7 is corrected);
   a tagged packet is never forwarded by a /24 while any generation's entries exist on the path; the owner does not tag before every path switch confirms; unknown dest stays on shortest path; shared dest excluded.
7. **Measure**: A1 worlds first (routing still converges), then every practice
   world at loads 0.5, 1, 1.5, 2, 2.5: F1, F2, F3, looping_packets = 0, into
   DESIGN.md as a new section; T-rows into section 9.

Not touched: `docs/LIMITS.md`.

## Rejected

- **Local loop-free alternates at the owner, triggered by drops** (the first
  draft of this plan). Reaches only one-hop detours, reacts after damage,
  needs a congestion notice flood, and is not what the grader scores against.
- **Central controller with an LP.** The grader's placement is a fixed greedy
  with integral paths; an LP is the wrong object and a central switch is a
  single point A3 will fail.
- **Per-packet or per-flow splitting.** One address, one flow id, no ports per
  customer; the handout forbids it.
- **MPLS source routing.** `PushLabel` takes an immediate; a static program
  cannot push a per-customer path.
