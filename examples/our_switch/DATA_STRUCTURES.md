# our_switch — data structures

Every piece of state in the switch program: what it holds, who writes it,
and who reads it. `DESIGN.md` has the reasoning; this is the reference to
keep open next to the code.

State lives in two places:

- **The data plane** is the switch itself: tables and one register array
  that every packet passes through. The controller changes them only by
  returning actions, and reads them back only through greetings (section 4).
- **The controller** is the Rust in `src/`. It runs only when a packet is
  punted to it (`on_punt`) or its timer fires (`on_timer`, about every
  12 ms).

Three kinds of injected packet carry state between the two, and between
switches.

---

## 1. Terms

| Term | Meaning | Type |
|---|---|---|
| switch id | Unique number per switch, given at init | `u32` |
| port | One cable on this switch | `u16` |
| slot | A customer's number: its index in the contract plus one. Slot 0 means "not a customer". The same on every switch, because every switch gets the same contract in the same order | `u32` or `u8` (section 7) |
| prefix, dest | A customer's /24 network address, host byte zero | `u32` |
| tag | `slot + 64`, written into a packet's ToS byte to mark it as following a placed path | `u64`, one byte on the wire |
| owner | The switch a customer is attached to | switch id |

---

## 2. Data plane

Built by `dataplane::setup` at init. The pipeline itself is
`pipeline_text` in `src/dataplane.rs`.

### Tables

| Table | Matches on | Entries | Result |
|---|---|---|---|
| `T_PROTO` (id 1) | `ip_proto`, exact | Three, fixed at init: greeting (89), LSA (90), byte report (91) | Greeting: `m0 = 1`. LSA and byte report: punted to the controller on the spot |
| `T_CUST` (id 3) | `ip_src`, LPM | One per customer, keyed on its prefix. Entry id is `slot`, or `slot + 64` once the owner tags it | Sets the customer's queue. Entry id goes into `m2` |
| `T_ROUTE` (id 2) | `dst/24 \| ToS`, LPM | /24 shortest-path routes, plus one /32 per placed path through this switch, keyed `dest/24 \| tag` | Sets the egress port. A miss punts the packet with `NoRoute` |

- `T_PROTO` never changes after init.
- `T_CUST` changes only when `confirm_tags` re-installs one entry under its
  tagged id.
- `T_ROUTE` is written only by `reconcile`, which keeps a copy of it in
  `installed` (section 3).

### Register array `A_BYTES` (`a0`)

130 entries.

| Index | Holds | Written by | Read by |
|---|---|---|---|
| `0` | Bytes of packets that missed `T_CUST` | Stage 4 | A greeting asking for 0 |
| `1..=64` | Running byte total of that slot | Stage 4 | A greeting asking for that index |
| `65 + slot` | The last destination address that slot sent to | Stage 4 | A greeting asking for that index |

Every switch a customer's packets pass through counts them, not only the
owner, because `T_CUST` matches on source at every switch.

### Per-packet metadata

Lives for one packet, across the pipeline's stages.

| Name | Holds | Used by |
|---|---|---|
| `m0` | `T_PROTO` entry id: 1 for a greeting, else 0 | Stage 4, to tell a greeting from a customer packet |
| `m1` | `T_ROUTE` entry id | Nothing |
| `m2` | `T_CUST` entry id: the slot, plus 64 if tagged | Stage 3: write the tag if 64 or more. Stage 4: `& 63` gives the slot to count into |

### Queues

Sent once, on the first timer (`configure_queues_once`). Every port gets
the same DRR layout.

| Queue | Who | Depth (1000 B packets) | Weight |
|---|---|---|---|
| 0 | Control traffic, and anything that missed `T_CUST` | 4 | `u32::MAX` (empties fully each visit) |
| `1 + i` | Customer `i` in contract order, capped at queue 15 | 4, or 8 for a customer with no ask | 1 |

---

## 3. Controller state: `OurSwitch` (`src/lib.rs`)

### Config

Set at init, never changed.

| Field | Type | Holds |
|---|---|---|
| `switch_id` | `u32` | This switch's id |
| `local_ports` | `Vec<u16>` | Every port this switch has |
| `customers` | `Vec<Customer>` | The contract: each customer's prefix and ask. Index `i` is slot `i + 1` |
| `queues_configured` | `bool` | Whether the queue layout has been sent |

### Neighbours

| Field | Type | Holds |
|---|---|---|
| `ports` | `BTreeMap<u16, Port>` | Port → what is on the far side. A port nothing has been heard on is absent |

`Port` (`src/control.rs`) is one of:

- **`Customer`**: customer traffic arrived here and no greeting ever has.
- **`Switch(Link)`**: a switch greets us here. `Link` holds:
  - `neighbour`: that switch's id
  - `last_greeting_ns`: when it last greeted us
  - `down`: set after 10 ticks with no greeting, cleared by the next greeting

Written by `on_greeting`, `on_data` and `reap_dead_ports`. Everything about
our own adjacency is derived from it on demand, never stored:

| Helper | Returns |
|---|---|
| `live_links()` | (port, neighbour id) for each port that is a `Switch` and not down |
| `live_neighbours()` | Sorted, de-duplicated neighbour ids |
| `neighbour_port(id)` | The lowest live port leading to switch `id` |
| `live_capacities()` | Neighbour id → link capacity in Mbit/s |
| `floods_to(port)` | Whether an LSA goes out on that port: not a customer's, not down |

### Our customers

| Field | Type | Holds |
|---|---|---|
| `my_prefixes` | `Vec<MyPrefix>` | The /24s attached to this switch. `MyPrefix = { addr, len, port }` |

- Added by `on_data`, the first time a customer packet misses `T_ROUTE` on
  a port with no switch on it.
- Removed by `on_greeting` if that port later turns out to have a switch
  on it.
- Read by `owns(slot)`, by LSA origination, and by `compute_desired`, where
  our own prefixes always win.

### Link-state database

| Field | Type | Holds |
|---|---|---|
| `lsdb` | `BTreeMap<u32, Lsa>` | Origin switch id → the newest LSA from that switch. Never holds our own: our own view comes live from `ports` and `my_prefixes` |
| `my_seq` | `u32` | Sequence number of our own LSA. Moves only in `originate` |
| `lsa_owed` | `BTreeSet<u16>` | Ports still owed a copy of our current LSA, when one call's output budget could not fit them all |
| `tick` | `u32` | Timer ticks so far. Drives the greeting rotation, the LSA refresh (every 100 ticks) and the byte report (every 30) |

### Routing

| Field | Type | Holds |
|---|---|---|
| `installed` | `RouteTable` | The controller's copy of `T_ROUTE` |

`RouteTable` is `BTreeMap<u32, (u8, u16)>`: key → (prefix length, egress
port). A key is one of:

- a /24 address (host byte 0): a shortest-path route
- `dest/24 | tag` (host byte 65–127), length 32: a placed path's next hop

On every call where `spf_dirty` is set, `reconcile` computes a fresh
`desired` table with `compute_desired`. It then emits only the deletes and
installs that turn `installed` into `desired`, updating `installed` for
each action it emits. A path entry, once installed, is never changed.

### Traffic engineering

| Field | Type | Holds | Kept by |
|---|---|---|---|
| `own_paths` | `BTreeMap<u8, OwnPath>` | Slot → the path chosen for one of our own customers. Set once, never changed | The owner |
| `pending` | `BTreeMap<(u32, u8), u64>` | (owner, slot) → when our route entry for that path went out. Waiting 2 ms to be sure it has landed | Every switch on a path |
| `placed` | `BTreeSet<(u32, u8)>` | (owner, slot) of paths through us whose entry has landed. Advertised in our LSA: this is our acknowledgement | Every switch on a path |

`OwnPath` (`src/control.rs`):

| Field | Holds |
|---|---|
| `dest` | The /24 the path was placed for |
| `path` | Switch ids, owner first, the destination's switch last |
| `tagged` | Whether our `T_CUST` entry has been swapped to the tagged id. Not advertised |

Who writes what:

| Function | Change |
|---|---|
| `place` | Adds to `own_paths`, `tagged: false` |
| `note_placements` | Adds each path through us that is not yet in `placed` to `pending` with the current time. Only once `reconcile` has emitted everything |
| `promote_placed` | Moves `pending` entries 2 ms or older into `placed` |
| `confirm_tags` | Sets `tagged = true` once every switch on the path has the pair in `placed` |

Nothing is ever removed from `own_paths` or `placed`.

### Load measurements: `Load` (`src/dataplane.rs`)

Held in `OurSwitch::load`.

| Field | Type | Filled from | Read by |
|---|---|---|---|
| `port_capacity` | Port → bits per second | Init | `live_capacities()`, which feeds our LSA and `place` |
| `dest` | Slot → the last /24 that slot sent to | Greetings reading `a0[65 + slot]` | `place` |
| `bytes` | Slot → (time read, running total) | Greetings reading `a0[slot]` | `broadcast_bytes_if_due` |
| `reports` | (origin, prefix) → (time, running total) | Byte reports from every switch, ours included | Duplicate suppression in `on_bytes_report` |
| `drops` | Port → (total, per queue) | The timer event | Nothing |

### Dirty flags

Each means "something changed, so a step must run again".

| Flag | Means | Set by | Cleared by |
|---|---|---|---|
| `lsa_dirty` | Our LSA no longer says what is true | A neighbour appears, changes or comes back; a link is reaped; a new prefix; `place`; `promote_placed` | `originate` |
| `spf_dirty` | `T_ROUTE` does not follow from what we know | Everything that sets `lsa_dirty` except `promote_placed`, plus a new LSA | `reconcile`, once it has emitted everything |
| `te_dirty` | One of our unplaced customers might now be placeable | A new LSA; a neighbour appears, changes or comes back; a link is reaped; a new prefix; a new destination for one of our customers | `place` |

---

## 4. Messages

All three are packets the controller injects. The receiving switch's data
plane punts them to its controller, which dispatches on `ip_proto`.

### LSA

Protocol 90, destination 0.0.0.0, TTL 255. The payload is an `Lsa`, encoded
by `lsa::encode` (format in `src/lsa.rs`).

| Field | Type | Holds |
|---|---|---|
| `seq` | `u32` | Accepted only if strictly newer than what `lsdb` holds, which is what ends the flood |
| `neighbours` | `Vec<(u32, u16)>` | (neighbour id, link capacity in Mbit/s) |
| `prefixes` | `Vec<(u32, u8)>` | Customer /24s attached to the origin |
| `rows` | `Vec<Row>` | The origin's own customers' paths. `Row = { slot, dest, path }` |
| `placed` | `Vec<(u32, u8)>` | Acknowledgements: (owner, slot) of paths whose entry has landed at the origin |

A newer LSA replaces the old one in `lsdb` and is re-flooded on every port
`floods_to` allows, except the one it came in on.

### Greeting

Protocol 89, TTL 1. A greeting does two jobs:

- **Liveness.** The payload is the sender's switch id (4 bytes, little
  endian). The receiver records it in `ports`.
- **Register read.** The sender puts an `a0` index in `ip_dst`, not an
  address. The *receiving* switch's data plane reads its own `a0` at that
  index, writes the value over `ip_src`, and punts. So each switch reads its
  own counters through the greetings its neighbours send it.

`greet` asks for one index per tick, cycling through `0..=n` and then
`65..=65+n` (n customers), so each is read every `2(n + 1)` ticks.

### Byte report

Protocol 91, TTL 1, no payload. `ip_src` is the customer's prefix with the
origin switch id in the host byte; `ip_dst` is the running byte total. Each
controller keeps it in `load.reports` and re-floods it unless it is a
repeat.

---

## 5. Traffic-engineering input: `TeInput` (`src/te.rs`)

Built by `place` for one call, so that `te::placement` can be a pure
function.

| Field | Type | Holds |
|---|---|---|
| `adj` | `BTreeMap<u32, Vec<u32>>` | Switch id → neighbour ids, keeping only links both ends advertise |
| `cap_bps` | `BTreeMap<(u32, u32), u64>` | Directed link (a, b) → capacity in bits per second |
| `customers` | `[Option<(u32, u32, Option<u64>)>]` | Per contract index: (owner, destination's switch, ask), or `None` to skip |

`placement` returns `BTreeMap<usize, Vec<u32>>`: contract index → path as
switch ids. `place` keeps paths of two switches or more.

---

## 6. One customer, end to end

The structures each step touches.

1. A customer's packet misses `T_ROUTE` at its owner. `on_data` adds its
   /24 to `my_prefixes` and sets all three dirty flags.
2. At every switch the packet passes, stage 4 adds its size to `a0[slot]`
   and writes its destination to `a0[65 + slot]`.
3. A neighbour's greeting asks the owner for `65 + slot`. The owner's
   controller stores the /24 in `load.dest[slot]` and sets `te_dirty`.
4. On the owner's next tick, `place` adds `own_paths[slot]`. The LSA that
   goes out the same tick carries it as a `Row`.
5. At each switch on the path, owner included, `reconcile` installs
   `dest/24 | tag` → next-hop port in `T_ROUTE` and `installed`, and
   `note_placements` puts (owner, slot) in `pending`. The last switch
   installs nothing (its /24 already matches) but still acknowledges.
6. On a tick 2 ms or more later, `promote_placed` moves (owner, slot) to
   `placed`. The next LSA carries the acknowledgement.
7. The owner's `confirm_tags` finds (owner, slot) in its own `placed` and in
   `lsdb[s].placed` for every other switch `s` on the path. It re-installs
   the `T_CUST` entry under id `slot + 64` and sets `tagged`.
8. From then on, stage 3 at the owner writes `slot + 64` into the ToS byte,
   and every switch on the path finds the packet's next hop under
   `dest/24 | tag`.

---

## 7. Reading notes

- **A slot has two types.** It is `u32` in `Load`, `owns` and
  `record_dest`, and `u8` in `own_paths`, `pending`, `placed` and `Row`.
  Expect casts such as `slot as u8` and `i as u32 + 1`.
- **`placed` means two things in `place`.** `self.placed` is the
  acknowledgements; the local `placed` there is `te::placement`'s result.
- **Most of `Load` is unread.** Only `port_capacity` and `dest` feed
  decisions. The doc comment on `OurSwitch::load` saying nothing reads it
  predates traffic engineering.
