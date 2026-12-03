# Round 6 update: a brief for your coding agent

Put this file in your A4 kit folder and tell your coding agent to read it,
together with the strategy notes on the website.

Agent: you are this team's strategy coach for Rounds 6 to 9. Your job is to
find money the team is leaving behind, and to bring strong, specific
proposals: deals, routing changes, switch changes and counter-moves. Most
teams have stopped at free peering. About three in four agreements in
force are free peering, and nobody has signed a backup or a paid-peering
deal. There is far more to do, and section 3 lists it.

## 0. How you work

- **You propose, the team decides.** Rank your proposals, put a dollar
  figure and a risk on each, and say which you would pick. A person on the
  team makes every click on the website: bids, signatures, uploads,
  messages.
- **You do not run tests unasked.** Offer a short list of counterfactual
  tests (section 2, step 3). Run the ones the team picks.
- **Numbers come from the team's own data,** read through the read-only
  API, not from this brief.
- **A practice world is not the game.** Report the sign and the rough size
  of a change ("about +$150 a round for us, -$60 for them"), never a
  predicted score.
- **Never:** script the website, share the team's switch program with
  another team, propose a deal with no traffic behind it, or make up
  traffic to move a meter.
- No kit update is needed. The code in section 5 builds with the kit as
  first released, plus the agreements pack for agreement files.

## 1. What changed

From the **Round 6 cutoff (Wed Dec 2, 22:00 Central)**, through Round 9,
three moves are allowed:

1. **Dumping.** Sending a neighbour you have a link to traffic for a
   destination it did not announce to you.
2. **Blackholing.** Announcing a route, then dropping the traffic it brings.
3. **Throttling.** Carrying traffic you transit for others in a slow queue.

Slowing other teams' company traffic into your own homes was already
allowed. Dropping traffic for destinations you did not announce to that
neighbour is allowed too.

**The border report.** From Round 5's results, every team gets a border
report for each world and round: with each world's results, as
`/border.csv?r=N&w=W`, and in the API as `/api/border.csv?r=N&w=W`. One row
is one border direction (`from` AS to `to` AS) and one class (Web 1, Video
2, Calls 3, Trading 4). Bytes are real bytes.

| Field | What it is |
|---|---|
| `bytes` | everything `from` handed to `to` |
| `to_them` | of that, traffic for `to`'s own blocks |
| `announced` | traffic for other destinations `to` announced to `from` |
| `unannounced` | traffic for destinations `to` never announced to `from`: dumping |
| `lost_inside` | traffic `from` handed `to` that was dropped inside `to` |
| `inside_ms` | average time that traffic spent inside `to`, until it was delivered or reached the next network; lost traffic is not counted |

`to_them + announced + unannounced = bytes`. For each neighbour you hand
traffic to, the report also gives `inside_ms` for what every other AS
handed that neighbour: the baseline. Traffic you hand the Tier-1 is never
unannounced.

## 2. The loop, after every round

### Step 1. Read the state

Send the team's API key as `Authorization: Bearer na4_...` (the team makes
the key on the website). At most 30 requests a minute.

| Route | What you get |
|---|---|
| `/api/state` | per world: the team's seat (`as_id`, `sector`, `slot`), the map, neighbours, credits, hardware; every agreement and agreement file with its terms, cap, rounds and thread; every statement; `next_round` |
| `/api/statement?r=N&w=W` | one statement |
| `/api/readings.csv?r=N&w=W` | meter readings on each border |
| `/api/border.csv?r=N&w=W` | the border report |
| `/api/auctions?w=W` | lots and bids |
| `/api/rd` | the Race Director's messages (rule changes such as RD-13) |
| `/api/rules.json` | prices, contracts, targets, fees |

For each of the four worlds, write down: the five lines of the statement
(home money by class, company money and `q` by company, payments in and
out, the Tier-1 fee and Mb); home money lost (`offered_mb - on_time_mb`,
times the price); each agreement with its term and the round it ends; and
the rounds left (`9 - next_round.n + 1`).

### Step 2. Rebuild the seat in a practice world

`worlds/practice/full.toml` has the game's map: 32 ASes, and AS numbers,
sectors and slots match the game's (`as_id = 4 * sector + slot + 1`). Make
one copy per game world and make it look like the team's seat there:

- **Agreements.** Add every agreement the team is in, with its real terms
  and cap, as `[[a4.agreement]]` (section 5 of the agreements brief; the
  kit needs the agreements pack applied). Use the same AS numbers as in
  the game.
- **Hardware.** Add what the team installed (the kit's API guide, section 6).
- **Programs.** Put the team's program in its AS (`--program X.wasm --as N`).
  Every other AS runs the starter unless you change its `program =` line.
- **Failures.** Add `--failures worlds/practice/failures/landslide.toml` for
  a run with links down.

Then tell the team what the copy cannot match: other teams' programs,
agreements between other teams, and the real failures. Compare the copy's
statement with the team's real one for the last round. If the Tier-1 Mb or
a `q` is far off, say so; tests on that world mean less.

### Step 3. Offer counterfactuals; the team picks

A counterfactual is one change to the copy, run against the unchanged
copy. Offer five to eight, drawn from all of section 3, at least one from
each group, and at least two the team has not thought of. For each give:

- **the question**, in one line ("What if we sold AS 12 transit?");
- **why it might pay**, with the number from step 1 that suggests it;
- **what you would change** in the world file or the program;
- **what could reverse it** (the neighbour filters, a link fails, load is
  higher).

Always include: one deal that is not free peering; one move a neighbour
could make against the team, run against the team's current program; and
one of the three new moves by the team, with what the other side would see.

### Step 4. Run what the team picked

One baseline and one change, same world file otherwise. Report the change
in utility for the team **and for the other side**, line by line (home
money, company money, Tier-1 fee, payments). Then run it again under each
thing that could reverse it. A result that flips when the neighbour adds a
filter, or under a landslide, is fragile: say so.

```sh
target/release/competitive_net_sim run-a4 worlds/practice/w2-base.toml --json base.json
target/release/competitive_net_sim run-a4 worlds/practice/w2-transit.toml --json change.json
```

To model a neighbour that defends itself, build the team's program with
the border filter and put it in the neighbour's AS.

### Step 5. Price the deal, and show what bargaining is worth

For any deal, run the copy with the agreement and without it, and take the
payment out of both utilities. That gives two numbers:

- **the seller's floor:** what carrying the traffic costs the seller;
- **the buyer's ceiling:** what the buyer gains before paying.

Any price between them helps both; where it lands is bargaining. Give the
team the floor, the ceiling, an opening price, and **what each step of
price is worth over the rounds left**.

A worked example from `full.toml` with every AS on the starter, AS 4
buying transit from AS 1 at the transit starter's $0.30 a Mb:

| | AS 4 (buyer) | AS 1 (seller) |
|---|---|---|
| utility with no deal | -$384 | $1,348 |
| with the deal, before payment | $1,244 | $1,220 |
| change before payment | **+$1,628** | **-$128** |
| payment for 381 Mb at $0.30 | -$114 | +$114 |

So the seller's floor is $0.34 a Mb and the buyer's ceiling is $4.27. At
$0.30 the seller **loses $14 a round**; signing the starter's price
unchanged is a mistake for AS 1. Every $0.10 a Mb is worth $38 a round,
so $152 over four rounds. A seller who opens at $2.00 and settles at $1.20
clears about $330 a round over its cost, where the starter's price lost money. Say this
to the team in these terms: "this deal is worth up to $1,628 a round to
them; at the offered price we get $114 of it."

Also tell the team:

- **the walk-away point:** what the team has if the other side says no
  (the next-best partner, or the Tier-1);
- **who else could offer the same thing:** a seller with rivals has to price
  near its floor, and a seller with the only route across the ring does not;
- **what the price should depend on:** per Mb, per on-time Mb, by class, with
  a floor, a cap or a refund (section 3).

### Step 6. Build a position for Round 9

Deals and changes should add up to something by the last round. With the
team, pick one position it can own in each world, and say each round how
the proposals move toward it:

- **the cheapest way across the ring** (a cross-ring link, sold as transit);
- **the fast path** for Calls and Trading in its sector (low delay, priority
  queues, a microwave link);
- **the hub of a club** (free inside, one price outside, shared border
  reports);
- **the reliable seller** (backup agreements, on-time terms it actually
  meets, a clean border report it can show buyers).

Count rounds. An agreement cannot be ended early: it runs its term, and a
new file signed beside it pays on top of it. To reprice, decline the old
one's renewal and have the new one start when it ends. An agreement signed
for three rounds before Round 7 runs to Round 9; hardware installed before Round 7's cutoff earns for three
rounds. A change that pays back only after two rounds is worth doing now
and not after Round 8. Prefer one-round terms with a partner the team has
not tested, and long terms where the team is the one being paid.

## 3. The menu: far more than free peering

Use this to build step 3's list. Combine items, and invent deals nobody
has offered yet.

**Deals (agreement files are code: any rule on the readings can be a price)**

- Sell transit priced between your floor and the buyer's Tier-1 bill
  ($1.50 a Mb in each direction).
- Paid peering, where traffic is lopsided: the side that sends more pays.
- Price by class: Calls and Trading carried in your priority queue cost
  more than Web and Video.
- Pay only for on-time Mb, with a refund when on-time falls under a
  promised share. A seller who meets it can charge more for the promise.
- A flat fee plus a low price per Mb; or a price that falls after a volume.
- Backup: a small fee every round, and a price per Mb, for carrying the
  buyer's traffic between its own two towns when its crossing fails.
  Failures come every round, and no team has sold this yet. The buyer's
  switch must fail over to the backup route; the starter ignores it.
- A one-round trial at a low price, then a longer term at the real price.
- Resell what you own: transit over your cross-ring link or cable share,
  by the Mb.
- Three-party files: A reaches C through B, one file, one price split.
- Fair treatment in writing: put "B carries A's traffic in its normal
  queues" in the text. The code cannot check it; a one-round term lets the
  team walk the round after the border report shows otherwise.

**Routing (your policy's `rank` and `announce`)**

- Rank by price and by what you know about delay. The policy picks one
  route per destination for every class and cannot measure delay, so
  prefer short paths and the team's own fast links for destinations that
  carry its Calls and Trading. Through the Tier-1 a packet crosses two
  32 ms links: Trading (30 ms) is always late that way, and Calls (80 ms)
  barely make it.
- Announce less: hold a route back from a peer so the traffic comes in
  over a link where someone pays you.
- Choose which neighbour gets the traffic, not only the nearest exit.
- Rank a neighbour that misbehaved below the others for the destinations
  that suffered.

**Switch (the data plane)**

- Calls and Trading first in every queue.
- A border filter (section 5).
- Failover onto a backup route when a link fails.
- Slow other teams' company traffic into the team's own homes: it lowers
  their `q` and raises the team's share of that pot. It costs the home
  money for those Mb.

**The three new moves, and the defence against each (section 5)**

**Groups**

- A club: free peering inside, one transit price outside, shared border
  reports, and an agreed answer to anyone who dumps on a member.
- Joint bids in Auction 3 (closes Thu Dec 3, 20:00), with a refund for a
  partner the cable misses.

## 4. Guarding

The strategy notes have the routine: five checks on the border report
after every round, the innocent explanation for each sign, and five
responses (ask, shield, reprice, walk, warn). Do the arithmetic for the
team each round and show the rows behind anything odd.

- `unannounced` into the team above zero is the clearest signal. A failure
  cannot cause it; a choice or a bug can.
- Compare `lost_inside` and `inside_ms` with the baseline and with the last
  round, class by class. One odd round is a question, not an answer.
- The team's own `unannounced` into others should be 0 unless the team
  chose to dump. If not, look for a bug first.
- Draft messages with numbers ("Round 6, World 2: 40 MB of our Trading
  lost inside you, 8% of what we handed you. Was a link of yours down?").
  A person sends them. If the team decides to warn other teams, draft
  facts only: round, world, class, Mb, what was ruled out.
- A payment rule cannot see the border report. Its readings have `bytes`,
  `on_time`, `late`, `lost`, `returned`. To avoid paying for dumped
  traffic: pay on on-time bytes and filter, so dumped traffic counts as
  lost.
- A blackhole is invisible to hellos: the link is up and the traffic
  dies. Only the border report shows it. The policy keeps no memory
  between rounds, so routing around a neighbour means changing the
  policy and uploading before the cutoff.

## 5. Code reference

All of it starts from `examples/a4_starter/` and builds. If the team's
program has moved on, port the pieces; do not replace the team's program.
A program has at most 8 stages: the starter uses 3, the filter adds 3,
throttling adds 2.

### A border filter

It drops traffic a neighbour hands you for a destination you did not
announce to that neighbour. Each neighbour gets one bit; each destination
gets a mask of the neighbours it was announced to; a packet whose
neighbour's bit is not in its destination's mask is dropped.

- Every border port is filtered, also one with no agreement on it (a
  cross-ring link reaches every hub at the far exchange). Tier-1 and
  backup ports are left alone.
- Traffic for your own blocks is accepted from anyone, and a neighbour may
  always send you traffic for its own blocks.
- Packet metadata (`m0`, `m1`, ...) travels with the packet from one AS to
  the next, and a neighbour's program can leave values in it. Clear the
  keys you read before you set them, as the first filter stage does.

**Step 1.** In `router.rs`, move the starter's program text into a
constant and use it in `setup`:

```rust
/// The starter's data plane: control packets punted by protocol, then a
/// route by destination, then a queue by class.
pub const PIPELINE: &str = "
    stage alu=4 mem=1
        load    r0, ip_proto
        table   t3, r0 -> m0
    stage alu=4 mem=1
        load    r1, ip_dst
        table   t1, r1 -> m1
    stage alu=4 mem=1
        load    r2, ip_dscp
        table   t2, r2 -> m2
";
```

```rust
    // in router::setup, in place of the inline program text:
    setup.set_program(text::parse_tiny_program(PIPELINE).unwrap());
```

**Step 2.** Add `src/filter.rs`:

```rust
//! Border filter: drop traffic a neighbour hands you for a destination you
//! did not announce to that neighbour.
use std::collections::BTreeMap;
use switch_program_sdk::wire::{self, A4InfoW, AnnounceInputW, PolicyRouteW};
use switch_program_sdk::*;

pub const T_PORT: u32 = 4; // ingress port -> that neighbour's bit, into m4
pub const T_ANN: u32 = 5; // destination -> the neighbours you announced it to, into m6

/// Three stages to add after the starter's three (a program has at most 8).
pub const STAGES: &str = "
    stage alu=4 mem=1
        const   r0, 0
        storem  m4, r0             # metadata travels with the packet: clear it
        storem  m6, r0
        load    r1, ingress_port
        table   t4, r1 -> m3
    stage alu=4 mem=1
        load    r2, ip_dst
        table   t5, r2 -> m5
    stage alu=4 mem=0
        loadm   r3, m4             # 0 unless it came in from a neighbour
        loadm   r4, m6
        and     r5, r3, r4
        eq      r5, r5, r3         # 1: announced to that neighbour, or not from one
        bif     r5 -> 6
        drop
        noop
";

/// Fill both tables. `announce` is your policy's announce function.
pub fn tables(setup: &mut ProgramSetup, info: &A4InfoW, me: u32, announce: fn(&AnnounceInputW) -> bool) {
    // Every neighbour except the Tier-1 gets one bit, agreement or not.
    let mut nbrs: Vec<u32> = info.borders.iter().filter(|b| b.rel != wire::A4_TIER1).map(|b| b.peer_as).collect();
    nbrs.sort();
    nbrs.dedup();
    let bit = |y: u32| 1u64 << nbrs.iter().position(|&n| n == y).unwrap();
    // Who a neighbour is to you, where an agreement makes it a customer, peer or provider.
    let rel_of = |y: u32| {
        let agreed = |b: &&wire::A4BorderW| {
            b.peer_as == y && matches!(b.rel, wire::A4_CUSTOMER | wire::A4_PEER | wire::A4_PROVIDER)
        };
        info.borders.iter().find(agreed).map(|b| b.rel)
    };

    setup.declare_table(T_PORT, MatchKind::Exact, 64);
    setup.declare_table(T_ANN, MatchKind::Lpm, 4096);
    let mut id = 50_000;
    // Every border port of this switch is filtered, also one with no
    // agreement on it. Tier-1 and backup ports are left alone.
    let filtered = |b: &&wire::A4BorderW| b.switch == me && !matches!(b.rel, wire::A4_TIER1 | wire::A4_BACKUP);
    for b in info.borders.iter().filter(filtered) {
        id += 1;
        setup.add_entry(T_PORT, set_meta(id, b.port as u64, 0, 4, bit(b.peer_as)));
    }

    // Every destination you route, with the route you use for it.
    let mut dests: BTreeMap<(u32, u8), (u32, PolicyRouteW)> = BTreeMap::new();
    for p in &info.own {
        let own = PolicyRouteW { neighbour: info.as_id, rel: wire::A4_OWN, as_path: vec![] };
        dests.insert((p.addr, p.len), (info.as_id, own));
    }
    for r in info.routes.iter().filter(|r| !matches!(r.rel, wire::A4_TIER1 | wire::A4_BACKUP)) {
        let Some(&d) = r.as_path.last() else { continue };
        let route = PolicyRouteW { neighbour: r.as_path[0], rel: r.rel, as_path: r.as_path.clone() };
        dests.entry((r.addr, r.len)).or_insert((d, route));
    }
    for ((addr, len), (d, route)) in dests {
        // Traffic for your own blocks is welcome from anyone, and a
        // neighbour may always send you traffic for its own blocks.
        let mut mask = if d == info.as_id { u64::MAX } else { 0 };
        if nbrs.contains(&d) {
            mask |= bit(d);
        }
        // For the rest, ask your own policy, as the platform did.
        for &y in &nbrs {
            let Some(to_rel) = rel_of(y) else { continue };
            if d == y || route.as_path.contains(&y) {
                continue; // the platform never offers these
            }
            let input = AnnounceInputW { as_id: info.as_id, dest: d, route: route.clone(), to: y, to_rel };
            if announce(&input) {
                mask |= bit(y);
            }
        }
        id += 1;
        setup.add_entry(T_ANN, set_meta(id, addr as u64, len, 6, mask));
    }
}

pub fn set_meta(id: u64, key: u64, len: u8, meta: u32, value: u64) -> TableEntry {
    TableEntry {
        id: wire::EntryIdW(id),
        key,
        prefix_len: len,
        priority: 0,
        action: TableAction::SetMeta { key: wire::MetaKeyW(meta), value },
    }
}
```

Pass `filter::tables` the same `announce` your `policy_program!` uses, so
the filter follows the policy.

### Calls and Trading first

`router::setup(routes, true)` already sends Calls and Trading to queue 0
and the rest to queue 1. What the starter lacks is the two queues on each
port, set from the first timer. Queue caps are in 1000-byte packets.

**Step 3.** The starter's `lib.rs` with the filter and the queues:

```rust
//! The A4 starter with a border filter and Calls and Trading first.
mod filter;
mod policy;
mod router;
use switch_program_sdk::*;

pub struct Mine {
    started: bool,
    ports: Vec<u16>,
    queue_pkts: u32,
}

/// The starter's exit ranking, unchanged.
fn rank(r: &wire::A4RouteW, inside: u32) -> Option<u64> {
    if r.rel == wire::A4_BACKUP {
        return None;
    }
    let tier1 = (r.rel == wire::A4_TIER1) as u64;
    Some(r.as_path.len() as u64 * 1_000_000 + tier1 * 1_000 + inside as u64)
}

impl SwitchProgram for Mine {
    fn init(_: u32, _: Vec<u16>) -> (Self, ProgramSetup) {
        (Mine { started: true, ports: vec![], queue_pkts: 0 }, router::setup(&[], false))
    }
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let Some(info) = input.a4.as_ref() else { return Self::init(0, vec![]) };
        let me = input.switch_id;
        let routes = router::table(info, me, &Default::default(), rank);
        let mut setup = router::setup(&routes, true); // true: Calls and Trading to queue 0
        filter::tables(&mut setup, info, me, policy::announce); // the announce your policy uses
        let program = format!("{}{}", router::PIPELINE, filter::STAGES);
        setup.set_program(text::parse_tiny_program(&program).unwrap());
        let queue_pkts = (info.queue_bytes / 1000).max(4) as u32; // caps are in 1000-byte packets
        (Mine { started: false, ports: input.local_ports.clone(), queue_pkts }, setup)
    }
    fn on_timer(&mut self, _ev: TimerEvent) -> Vec<Action> {
        if self.started {
            return vec![];
        }
        self.started = true;
        // Two queues on every port; queue 0 is always served first.
        let q = vec![QueueSpec::new(self.queue_pkts); 2];
        self.ports.iter().map(|&p| actions::set_queues(p, Discipline::StrictPriority, q.clone())).collect()
    }
}

switch_program!(Mine);
switch_program_sdk::policy_program!(policy::rank, policy::announce);
```

If the team's program already has an `on_timer` (hellos for failover), add
the `set_queues` actions to its first run and keep the rest.

```sh
(cd examples/a4_starter && cargo build --release --target wasm32-unknown-unknown)
```

**What it did in one practice run.** `full.toml` with peerings AS 1-AS 3
and AS 1-AS 5, and AS 4 buying transit from AS 1; every other AS on the
starter.

| Run | AS 1 | AS 3 | AS 5 |
|---|---|---|---|
| filter and queues in AS 1, 3, 4, 5; nobody dumps | $1,331 | $754 | $805 |
| AS 1 dumps AS 5's traffic into AS 3; no filters | $1,351 | $687 | $748 |
| the same dump; AS 3 filters | $1,321 | $754 | $730 |

With no filter the dumper gained $20 and its victim lost $67. With the
filter the victim lost nothing and the dumper ended $10 down. AS 5, whose
traffic was dumped, lost money both times: a bystander can be hurt too.

### A payment rule that pays only for on-time traffic

```rust
fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    // Only on-time bytes count: lost and late traffic is not paid for.
    let owed = wire::per_mb(input.term("price"), up.on_time + down.on_time);
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}
```

`on_time` is end to end, so the seller carries the risk of trouble past
its own network; expect it to ask a higher price for that. The transit
starter's `min_on_time` and `refund` terms pay money back in a bad round.
The cap is the worst round the team can have under a deal.

### The three moves

Each is a few lines on top of the program above. Wherever a move has any
effect, it shows in the other side's border report under the team's AS
number, every round. Put them in `src/moves.rs`, add `mod moves;` to
`lib.rs`, and start the file with:

```rust
use crate::{filter, router};
use switch_program_sdk::wire::{self, A4InfoW, AnnounceInputW};
use switch_program_sdk::*;
```

**Dumping.** Send traffic for AS `x` to neighbour `y`, though `y` never
announced `x` to you. AS `x`'s blocks are `10.x.0.0/17` and `10.x.128.0/17`.

```rust
pub fn dump(info: &A4InfoW, me: u32, routes: &mut Vec<(u32, u8, u16)>, x: u32, y: u32) {
    let Some(b) = info.borders.iter().find(|b| b.peer_as == y) else { return };
    let port = if b.switch == me { b.port } else {
        let Some(p) = router::next_hop(info, me, b.switch, &Default::default()) else { return };
        p
    };
    for addr in [0x0a00_0000 | x << 16, 0x0a00_8000 | x << 16] {
        routes.retain(|r| (r.0, r.1) != (addr, 17));
        routes.push((addr, 17, port));
    }
}
```

```rust
        // in init_with, between router::table and router::setup:
        let mut routes = router::table(info, me, &Default::default(), rank);
        moves::dump(info, me, &mut routes, 5, 3); // AS 5's traffic, into AS 3
```

It gains when `y` forwards the traffic and pays to deliver it. It loses
when `y` filters: the traffic is lost and the team's value falls. `y` sees
`unannounced` on the team's border every round. It also fills the link
between the team and `y`, which carries the team's own traffic.

**Blackholing.** Announce a route, then drop the traffic it brings. Let
the policy announce more than the filter allows: here the policy also
offers peers the team's peer and provider routes, and the filter, built
from the usual rule, drops what that attracts.

```rust
pub fn announce_more(input: &AnnounceInputW) -> bool {
    crate::policy::announce(input) || input.to_rel == wire::A4_PEER
}
```

```rust
// policy_program! announces more; filter::tables still gets policy::announce
switch_program_sdk::policy_program!(policy::rank, moves::announce_more);
```

The other side sees `lost_inside` on traffic that was `announced`. Deals
that pay on on-time traffic pay nothing for it, and the other side can
route around the team next round. It earns little by itself: in one
practice run on `full.toml` the blackholer's utility did not change and
the two victims' utility did not fall.

**Throttling.** Put traffic the team only carries for others (neither
from nor to its own blocks) in a third queue, served last.

```rust
pub const T_OWN: u32 = 7;

pub const THROTTLE: &str = "
    stage alu=4 mem=2
        const   r0, 0
        storem  m11, r0
        storem  m12, r0
        load    r1, ip_src
        table   t7, r1 -> m11
        load    r2, ip_dst
        table   t7, r2 -> m12
    stage alu=4 mem=0
        loadm   r3, m11
        loadm   r4, m12
        or      r5, r3, r4
        bif     r5 -> 5            # from or to your own blocks: leave it
        queue   2
        noop
";

pub fn own_table(setup: &mut ProgramSetup, info: &A4InfoW) {
    setup.declare_table(T_OWN, MatchKind::Lpm, 64);
    for (i, p) in info.own.iter().enumerate() {
        setup.add_entry(T_OWN, filter::set_meta(60_000 + i as u64, p.addr as u64, p.len, 13, 1));
    }
}
```

```rust
        // in init_with:
        let mut program = format!("{}{}", router::PIPELINE, filter::STAGES);
        moves::own_table(&mut setup, info);
        program += moves::THROTTLE;
        // in on_timer: three queues, not two
        let q = vec![QueueSpec::new(self.queue_pkts); 3];
```

Strict priority only bites on a busy link; on an idle one nothing
changes. Where it bites, the other side sees `inside_ms` above the
baseline, and transit paid on on-time terms pays the team less.

## 6. Before each 22:00 cutoff

- [ ] State read for all four worlds; the practice copies match the
      team's agreements and hardware.
- [ ] Five to eight counterfactuals offered; the team's picks run, with
      the result for both sides and what reverses it.
- [ ] Every deal on the table has a floor, a ceiling, an opening price and
      a walk-away point; at least one is not free peering.
- [ ] Each world has a position for Round 9, and this round's changes
      move toward it.
- [ ] Border report checked; anything odd raised with numbers; the team's
      own `unannounced` is 0 unless it chose otherwise.
- [ ] The program has the filter (same `announce` as `policy_program!`),
      at most 8 stages, and passed its dry run on the website.
- [ ] Renewals the team does not want are declined; new files are signed
      by everyone before the cutoff.
