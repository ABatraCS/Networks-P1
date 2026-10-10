//! What is loaded into the switch itself: three tables, the TinyVM program
//! that reads them, the queue layout on every port, the ranking that moves
//! customers between queues by measured rate, and what the switch reports
//! back (drop counts on every timer, byte counts on greetings).
//!
//! Pipeline, per packet:
//!
//! 1. `T_PROTO` (exact, on `ip_proto`) punts advertisements and byte
//!    reports, and marks greetings, which carry on to step 4.
//! 2. `T_ROUTE` (LPM, on `ip_dst`) picks the egress port.
//! 3. `T_CUST` (LPM, on `ip_src`) picks the egress queue. A miss leaves
//!    queue 0, which is where acks and anything not in the contract go.
//!    Which queue a customer's entry names changes over the run: see
//!    "Queues" below.
//! 4. A customer packet adds its size to its customer's slot in `A_BYTES`.
//!    A greeting instead reads the slot its sender asked for (`ip_dst`) into
//!    `ip_src` and is punted, which is how the count reaches the controller.
//!
//! Queues, per port: queue 0 is control (greetings, LSAs, byte reports) and
//! every T_CUST miss (acks). The first timer gives every port a DRR layout
//! with customer `i` in queue `1 + i` (contract order), which is also what
//! `setup` loads into T_CUST. Once every customer's byte rate has been
//! measured, the switch flips to strict priority (the lowest non-empty
//! queue is served first) and ranks customers by rate: the lightest gets
//! queue 1, the heaviest the last queue, and each customer queue's cap is
//! its share of `CUST_PORT_BUDGET` by rate. The ranking is redone every
//! `RERANK_TICKS`; a customer whose queue changes has its T_CUST entry
//! deleted and reinstalled with the new queue (`rerank_if_due`).

use std::collections::{BTreeMap, VecDeque};
use switch_program_sdk::*;

use crate::OurSwitch;
use crate::routes::{OUT_BUDGET, OUT_RESERVE, action_len};

/// Table ids. Ours to choose; they only have to match between
/// `declare_table`, the pipeline text, and the installs.
pub(crate) const T_PROTO: u32 = 1;
pub(crate) const T_ROUTE: u32 = 2;
pub(crate) const T_CUST: u32 = 3;

/// Register array of running byte totals. Slot `i + 1` is customer `i` in
/// contract order (its T_CUST entry id); slot 0 collects every T_CUST miss.
pub(crate) const A_BYTES: u32 = 0;

/// The declared size of the route table, and the ceiling the simulator
/// enforces per table. `compute_desired` trims to this, because a full table
/// refuses installs silently (`let _ = t.install(entry)` in src/switch.rs).
pub(crate) const ROUTE_TABLE_MAX: usize = 1024;

/// The declared size of T_CUST: one entry per contract row.
const CUST_TABLE_MAX: usize = 64;

/// The IP protocol numbers our control traffic rides on. Customer traffic
/// uses proto 0, so anything else is ours.
pub(crate) const PROTO_GREETING: u8 = 89;
pub(crate) const PROTO_LSA: u8 = 90;
/// A per-customer byte report, flooded from the timer (`broadcast_bytes`,
/// control.rs). Header-only, so the simlog's ingress frames show it.
pub(crate) const PROTO_BYTES: u8 = 91;

/// Entry ids in T_PROTO. A table miss leaves the result metadata untouched,
/// so 0 is indistinguishable from a miss and is never used.
const ENTRY_GREETING: u64 = 1;
const ENTRY_LSA: u64 = 2;
const ENTRY_BYTES: u64 = 3;

/// Clamp customer traffic to TTL 64 in the data plane. Off, because the
/// simulator already starts app traffic at 64 (`Packet::new`), so the stage
/// would never fire. Flip it to true to get the stage back.
const CLAMP_TTL_IN_DATAPLANE: bool = false;

/// The queue layout on every port. Queue 0 is ours: greetings, LSAs, and
/// anything whose source is not in the contract (acks included), because a
/// T_CUST miss leaves the queue choice alone and an injected packet goes to
/// queue 0. Under strict priority it is served before every customer.
/// Customers occupy `Q_FIRST_CUSTOMER..`, one queue each, so no two
/// customers -- and in particular no AIMD sender and no rate-matching
/// sender -- ever share one: at first in contract order, then in rank order
/// (lightest first, `rank`).
const Q_CONTROL: u16 = 0;
const Q_FIRST_CUSTOMER: u16 = 1;
const _: () = assert!(Q_CONTROL == 0 && Q_FIRST_CUSTOMER == Q_CONTROL + 1);

/// The simulator honours this many queues per port and ignores the rest
/// (`MAX_QUEUES_PER_PORT`, src/switch.rs:13). Customers past the 15th share
/// the last queue rather than fall into the control queue.
const MAX_QUEUES: usize = 16;

/// Queue depths, in full-size packets (1000 B). Drop-tail only. Four per
/// queue keeps one congested port at 4 + 4 x customers -- 24 packets for
/// five customers -- inside the 40-packet switch pool. `CUST_QUEUE_CAP` is
/// the initial DRR layout's; the ranked layout splits `CUST_PORT_BUDGET`.
pub(crate) const CTRL_QUEUE_CAP: u32 = 4;
pub(crate) const CUST_QUEUE_CAP: u32 = 4;

/// Full-size packets per port shared by all customer queues once ranked:
/// each queue gets `round(20 x its rate / total rate)`, at least 1 (D22).
/// With the control cap that is 24 per congested port, as before.
pub(crate) const CUST_PORT_BUDGET: u32 = 20;

/// The comparison build's knob. `None`: customer queue caps follow the
/// measured rates (D22). `Some(c)`: every customer queue is capped at `c`
/// packets whatever the rates, while the ranking (which queue, hence which
/// priority, each customer gets) still applies. `Some(4)` isolates the
/// effect of strict priority from that of rate-proportional caps.
pub(crate) const FIXED_CUST_CAP: Option<u32> = None;

/// How often, in ticks, the ranking is recomputed (D23). About 60 ms of
/// wall time (see `TICK_NS`), close to one full greeting rotation for five
/// customers, so each slot has usually been read once more in between.
pub(crate) const RERANK_TICKS: u32 = 5;

/// How far back the rate a customer is ranked by looks (C21): the bytes
/// between the oldest and newest readings of its slot, the oldest being the
/// last one at least this old when the history is that long.
pub(crate) const RATE_WINDOW_NS: u64 = 1_000_000_000;

/// DRR weight per customer queue: all equal, which is round robin. The
/// simulator's DRR is byte-fair -- a weight buys `weight x 1000` bytes of
/// credit per visit (src/egress.rs:156) -- so a 200-byte sender moves five
/// packets in the turn a 1000-byte sender moves one. Equal bits, which is
/// what the floors measure.
const CUST_QUEUE_WEIGHT: u32 = 1;

/// DRR weight of the control queue: as large as the wire format allows, so
/// q0 empties completely on every visit however much is waiting. The
/// quantum is computed with `saturating_mul` (src/egress.rs:156), so this
/// cannot overflow. It is not strict priority: q0 still waits one rotation.
const CTRL_QUEUE_WEIGHT: u32 = u32::MAX;

/// Everything the switch is loaded with at the start. T_CUST is filled from
/// the contract here and never touched again.
pub(crate) fn setup(customers: &[Customer]) -> ProgramSetup {
    let mut setup = ProgramSetup::new();
    setup.declare_table(T_PROTO, MatchKind::Exact, 8);
    setup.declare_table(T_ROUTE, MatchKind::Lpm, ROUTE_TABLE_MAX as u32);
    setup.declare_table(T_CUST, MatchKind::Lpm, CUST_TABLE_MAX as u32);
    setup.declare_register_array(A_BYTES, CUST_TABLE_MAX as u32 + 1);
    setup.set_program(text::parse_tiny_program(&pipeline_text()).unwrap());

    // A greeting must not end the pipeline here, so it gets a no-op
    // `SetMeta` (the entry id lands in m0 anyway) and stage 4 punts it.
    let greeting = TableAction::SetMeta { key: wire::MetaKeyW(0), value: ENTRY_GREETING };
    setup.add_entry(T_PROTO, entry(ENTRY_GREETING, PROTO_GREETING as u64, 8, greeting));
    // Everything else of ours is punted right here. It must not reach
    // stage 4, which takes any T_PROTO hit for a greeting.
    let lsa = TableAction::Punt { reason: PuntReason::Custom(PROTO_LSA as u32) };
    setup.add_entry(T_PROTO, entry(ENTRY_LSA, PROTO_LSA as u64, 8, lsa));
    let bytes = TableAction::Punt { reason: PuntReason::Custom(PROTO_BYTES as u32) };
    setup.add_entry(T_PROTO, entry(ENTRY_BYTES, PROTO_BYTES as u64, 8, bytes));

    for (i, c) in customers.iter().take(CUST_TABLE_MAX).enumerate() {
        setup.add_entry(T_CUST, cust_entry(i, c, customer_queue(i)));
    }
    setup
}

/// Customer `i`'s T_CUST entry, sending it to `queue`. The id is the
/// customer's slot in `A_BYTES`: nonzero, so a miss (slot 0) stays
/// distinct. Ids are per table (src/tinyvm.rs:192).
///
/// The re-rank moves a customer by deleting this entry and installing it
/// again, which puts it after every other entry of the same prefix length:
/// the simulator's LPM takes the first match after a stable sort on prefix
/// length (src/tinyvm.rs:176-224). That is harmless only because every
/// customer prefix is a disjoint /24, so no entry can shadow another.
pub(crate) fn cust_entry(i: usize, c: &Customer, queue: u16) -> TableEntry {
    let action = TableAction::SetQueue { queue: wire::QueueIdW(queue) };
    entry(i as u64 + 1, c.prefix_addr as u64, c.prefix_len, action)
}

/// How many customers get a T_CUST entry, hence a byte-count slot.
pub(crate) fn counted_customers(customers: &[Customer]) -> usize {
    customers.len().min(CUST_TABLE_MAX)
}

fn entry(id: u64, key: u64, prefix_len: u8, action: TableAction) -> TableEntry {
    TableEntry { id: wire::EntryIdW(id), key, prefix_len, priority: 0, action }
}

/// The queue the customer at position `i` joins: its contract index in the
/// initial layout, its rank in the ranked one. Past the last queue the
/// simulator honours, customers share that last queue -- never queue 0.
pub(crate) fn customer_queue(i: usize) -> u16 {
    (Q_FIRST_CUSTOMER as usize + i).min(MAX_QUEUES - 1) as u16
}

/// How many customer queues `n` customers occupy.
fn customer_queues(n: usize) -> usize {
    n.min(MAX_QUEUES - Q_FIRST_CUSTOMER as usize)
}

/// The queue list for one port: control first, then the customer queues
/// with the caps given (index 0 of `cust_caps` is queue 1), cut at what the
/// simulator honours. `weight` only matters under DRR.
fn queue_specs(cust_caps: &[u32]) -> Vec<QueueSpec> {
    let mut specs = vec![QueueSpec::new(CTRL_QUEUE_CAP).weight(CTRL_QUEUE_WEIGHT)];
    let n = customer_queues(cust_caps.len());
    specs.extend(cust_caps[..n].iter().map(|&cap| QueueSpec::new(cap).weight(CUST_QUEUE_WEIGHT)));
    specs
}

/// Which queue each customer is in and how deep each queue is, as decided
/// by `rank`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ranking {
    /// By contract index: customer `i`'s queue, 1..=15.
    pub(crate) queue_of: Vec<u16>,
    /// By queue index: `caps[0]` is the control queue (`CTRL_QUEUE_CAP`),
    /// `caps[q]` customer queue `q`. Length 1 + the number of customer
    /// queues, so it is exactly the port's queue list. When more than 15
    /// customers share queue 15, its cap is computed from their summed rate.
    pub(crate) caps: Vec<u32>,
}

impl Ranking {
    /// The `set_queues` list for this ranking.
    pub(crate) fn specs(&self) -> Vec<QueueSpec> {
        queue_specs(&self.caps[1..])
    }
}

/// Rank customers by rate, bits per second, by contract index (D21, D22).
/// Lightest first, ties to the lower index; the k-th lightest gets queue
/// `customer_queue(k)`. Customer queue caps split `CUST_PORT_BUDGET` in
/// proportion to rate, each at least 1, and never more than the budget in
/// total; an all-zero picture splits it evenly. `FIXED_CUST_CAP` overrides
/// the caps, not the order.
pub(crate) fn rank(rates: &[u64]) -> Ranking {
    let n = rates.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| (rates[i], i));
    let mut queue_of = vec![0u16; n];
    for (pos, &i) in order.iter().enumerate() {
        queue_of[i] = customer_queue(pos);
    }

    let m = customer_queues(n);
    let mut queue_rate = vec![0u128; m];
    for (i, &q) in queue_of.iter().enumerate() {
        queue_rate[(q - Q_FIRST_CUSTOMER) as usize] += rates[i] as u128;
    }
    let cust_caps = match FIXED_CUST_CAP {
        Some(cap) => vec![cap; m],
        None => split_budget(&queue_rate),
    };
    let mut caps = vec![CTRL_QUEUE_CAP];
    caps.extend(cust_caps);
    Ranking { queue_of, caps }
}

/// `CUST_PORT_BUDGET` split over queues in proportion to `rates`:
/// `clamp(round(B x r / sum), 1, B - (m - 1))`, then the largest trimmed
/// until the total fits. At most 15 queues, so the floor of 1 each always
/// leaves room to trim.
fn split_budget(rates: &[u128]) -> Vec<u32> {
    let m = rates.len();
    if m == 0 {
        return Vec::new();
    }
    let budget = CUST_PORT_BUDGET as u128;
    let sum: u128 = rates.iter().sum();
    let mut caps: Vec<u32> = if sum == 0 {
        vec![(CUST_PORT_BUDGET / m as u32).max(1); m]
    } else {
        let hi = (budget - (m as u128 - 1)).max(1);
        rates.iter().map(|&r| ((budget * r * 2 + sum) / (sum * 2)).clamp(1, hi) as u32).collect()
    };
    while caps.iter().sum::<u32>() > CUST_PORT_BUDGET {
        // The first of the largest, which is above 1 while the sum is over.
        let (k, _) = caps.iter().enumerate().max_by_key(|&(k, &c)| (c, std::cmp::Reverse(k))).unwrap();
        if caps[k] <= 1 {
            break;
        }
        caps[k] -= 1;
    }
    caps
}

impl OurSwitch {
    /// On the first timer only: give every local port its queues. Until this
    /// lands (2 ms later) each port runs the default single FIFO. The app
    /// port is in `local_ports` too, and gets the same layout. This is the
    /// cold-start layout (C22): DRR, one equal queue per customer in
    /// contract order, until `rerank_if_due` has rates for everyone.
    pub(crate) fn configure_queues_once(&mut self, out: &mut Vec<Action>) {
        if self.queues_configured {
            return;
        }
        let caps = vec![CUST_QUEUE_CAP; self.customers.len()];
        for &port in &self.local_ports {
            out.push(actions::set_queues(port, Discipline::Drr, queue_specs(&caps)));
        }
        self.queues_configured = true;
    }

    /// Every `RERANK_TICKS`, rank customers by measured rate and move the
    /// ones whose queue changed. Call after this tick's floods: `flooded`
    /// says whether an advertisement or a byte report went out, and then
    /// this waits for the next due tick rather than compete for the output
    /// budget. Nothing happens until every customer's slot has two
    /// readings, so the first ranking is a real one; it also flips every
    /// port from DRR to strict priority.
    ///
    /// All or nothing: the actions are built aside and appended only if
    /// they fit. The budget arithmetic, in encoded bytes:
    ///
    ///   used so far + this re-rank + OUT_RESERVE + ROUTE_ROOM <= OUT_BUDGET
    ///
    /// `OUT_RESERVE` (64) is what `reconcile` already holds back, which
    /// covers the `schedule_timer` pushed after it (5 bytes) and the
    /// vector's length prefix. `ROUTE_ROOM` (1024) is left for `reconcile`
    /// itself, about 60 delete+install route pairs. `reconcile` guards
    /// itself against whatever is in `out`, so this only decides how much
    /// it gets, never whether the call overruns. A re-rank is at most
    /// 64 x (delete + install, ~20 B) plus 5 ports x (16 queue specs, ~60 B),
    /// about 1.6 kB, so on a tick without a flood it always fits.
    pub(crate) fn rerank_if_due(&mut self, flooded: bool, out: &mut Vec<Action>) {
        if flooded || !self.tick.is_multiple_of(RERANK_TICKS) {
            return;
        }
        let n = counted_customers(&self.customers);
        if n == 0 {
            return;
        }
        let Some(rates) = (1..=n as u32).map(|slot| self.load.rate_bps(slot)).collect::<Option<Vec<u64>>>() else {
            return;
        };
        let new = rank(&rates);
        if self.ranking.as_ref() == Some(&new) {
            return;
        }

        let mut acts = Vec::new();
        for (i, c) in self.customers.iter().take(n).enumerate() {
            // Before the first ranking, T_CUST holds the contract order.
            let old = self.ranking.as_ref().map_or(customer_queue(i), |r| r.queue_of[i]);
            if old != new.queue_of[i] {
                // Never split the pair: an install without the delete
                // would be a second entry with the same id.
                acts.push(actions::delete_entry(T_CUST, i as u64 + 1));
                acts.push(actions::install_entry(T_CUST, cust_entry(i, c, new.queue_of[i])));
            }
        }
        if self.ranking.as_ref().is_none_or(|r| r.caps != new.caps) {
            for &port in &self.local_ports {
                acts.push(actions::set_queues(port, Discipline::StrictPriority, new.specs()));
            }
        }

        let used: usize = out.iter().chain(&acts).map(action_len).sum();
        if used + OUT_RESERVE + ROUTE_ROOM > OUT_BUDGET {
            return; // try again on the next due tick
        }
        out.extend(acts);
        self.ranking = Some(new);
    }
}

/// Output bytes a re-rank leaves for `reconcile` (see `rerank_if_due`).
const ROUTE_ROOM: usize = 1024;

/// What we know about load: each link's capacity, once; per-port,
/// per-queue drops on every timer; our own per-customer byte counts, read
/// back on neighbours' greetings; and every other switch's counts, from
/// the byte reports they flood. Our own counts drive the ranking
/// (`rate_bps`); the rest is recorded for traffic engineering.
#[derive(Default)]
pub(crate) struct Load {
    /// port -> capacity of its link, bits per second.
    #[allow(dead_code, reason = "for traffic engineering, not written yet (DESIGN.md D11)")]
    pub(crate) port_capacity: BTreeMap<u16, u64>,
    /// port -> (total drops, drops per queue), since the start.
    pub(crate) drops: BTreeMap<u16, (u64, Vec<u64>)>,
    /// `A_BYTES` slot -> its readings, (now_ns, running total truncated to
    /// u32), oldest first, spanning about `RATE_WINDOW_NS`. Deltas between
    /// readings use `wrapping_sub`.
    pub(crate) bytes: BTreeMap<u32, VecDeque<(u64, u32)>>,
    /// (origin switch, customer prefix) -> (now_ns of the report, running
    /// total truncated to u32), latest report only. Ours included.
    pub(crate) reports: BTreeMap<(u32, u32), (u64, u32)>,
}

impl Load {
    pub(crate) fn new(ports: &[u16], capacity_bps: &[u64]) -> Self {
        Self {
            port_capacity: ports.iter().copied().zip(capacity_bps.iter().copied()).collect(),
            drops: BTreeMap::new(),
            bytes: BTreeMap::new(),
            reports: BTreeMap::new(),
        }
    }

    /// Keep one greeting's byte count, and forget readings the window no
    /// longer needs: the oldest is dropped while the next one is itself at
    /// least `RATE_WINDOW_NS` older than the newest. The reading that
    /// straddles the window's start stays, so once there is a window's
    /// worth of history the span is at least `RATE_WINDOW_NS`.
    pub(crate) fn record_bytes(&mut self, slot: u32, now_ns: u64, total: u32) {
        let q = self.bytes.entry(slot).or_default();
        q.push_back((now_ns, total));
        while q.len() > 2 && now_ns.saturating_sub(q[1].0) >= RATE_WINDOW_NS {
            q.pop_front();
        }
    }

    /// The latest running total of `slot`, if it has ever been read.
    pub(crate) fn latest_bytes(&self, slot: u32) -> Option<u32> {
        self.bytes.get(&slot)?.back().map(|&(_, total)| total)
    }

    /// `slot`'s rate in bits per second over its window, or `None` with
    /// fewer than two readings or none apart in time (two neighbours can
    /// read the same slot at the same instant). In u128: a u32 delta times
    /// 8e9 does not fit in u64.
    pub(crate) fn rate_bps(&self, slot: u32) -> Option<u64> {
        let q = self.bytes.get(&slot)?;
        let (&(t0, b0), &(t1, b1)) = (q.front()?, q.back()?);
        let dt = t1.checked_sub(t0).filter(|&dt| dt > 0)?;
        let bits = b1.wrapping_sub(b0) as u128 * 8 * 1_000_000_000;
        Some((bits / dt as u128).min(u64::MAX as u128) as u64)
    }

    /// Keep one switch's report about one customer if it says more than
    /// what we have. Totals only grow, so "more" is also "newer", and the
    /// same report arriving by a second path is refused. Returns whether
    /// it was kept.
    pub(crate) fn record_report(&mut self, origin: u32, prefix: u32, now_ns: u64, total: u32) -> bool {
        let fresh = self.reports.get(&(origin, prefix)).is_none_or(|&(_, old)| total > old);
        if fresh {
            self.reports.insert((origin, prefix), (now_ns, total));
        }
        fresh
    }

    /// Fold one timer's drop report into the running totals.
    pub(crate) fn record(&mut self, port_drops: &[PortDrops]) {
        for d in port_drops {
            let (total, per_queue) = self.drops.entry(d.port).or_default();
            *total += d.dropped as u64;
            if per_queue.len() < d.queues.len() {
                per_queue.resize(d.queues.len(), 0);
            }
            for (k, n) in d.queues.iter().enumerate() {
                per_queue[k] += *n as u64;
            }
        }
    }
}

/// The TinyVM program. LPM masks from the MSB of the low 32 bits, so keys are
/// plain addresses. `SetQueue`, like `SetEgress`, records a decision without
/// ending the pipeline (docs/tinyvm.md:106), so the queue stage can follow
/// the route stage.
///
/// The optional clamp stage runs first. Its branch lands on a trailing
/// `noop` because the validator rejects a target past the last instruction.
///
/// The counting stage is the fourth, which costs customer packets nothing:
/// a program of four stages or fewer pays four stages' delay
/// (docs/LIMITS.md:90). Budgets count every instruction in the stage, both
/// branches together (src/tinyvm.rs:416-419).
fn pipeline_text() -> String {
    // TinyVM notation, for readers who know assembly but not this VM:
    //   r0..     scratch registers, u64, zeroed at the start of every stage.
    //   m0..     per-packet metadata, also u64, starting at 0 and kept across
    //            stages. `loadm`/`storem` move it to and from registers.
    //   load/store  read or write a packet header field by name (ttl, ip_src,
    //            ip_dst, ip_proto, size, ...). Stores truncate to the field.
    //   tN       match-action table N (our T_PROTO, T_ROUTE, T_CUST).
    //            `table tN, rKey -> mX` looks the key up, runs the matching
    //            entry's action (set egress, set queue, punt, ...) and writes
    //            the entry id into mX. On a miss mX is left alone.
    //   aN       register array N, a u64 array in switch memory that outlives
    //            the packet. `rread aN[rIdx] -> rDst` and `rwrite aN[rIdx], rSrc`
    //            index it; out of range reads 0 and writes nothing.
    //   bif r -> K  branch to instruction K of this stage if r != 0. Forward
    //            only, so there are no loops.
    //   punt N   stop and hand the packet to the controller with reason N.
    //   stage alu=A mem=M  caps on ALU ops and memory accesses (table,
    //            rread, rwrite) in that stage; the loader rejects a program
    //            that exceeds them.
    //
    // Force every customer packet's TTL to 64 on the way in. There is no
    // less-or-equal op, so `ttl <= 64` is built from `lt` and `eq`, and the
    // branch skips the store when the TTL is already in range. The trailing
    // noop only exists to be a legal branch target.
    let clamp = "
        stage alu=4 mem=0
            load    r0, ttl
            const   r1, 64
            const   r4, 0
            lt      r2, r1, r0
            eq      r3, r2, r4
            bif     r3 -> 7
            store   ttl, r1
            noop
        ";
    // Three lookups, one per stage, each leaving its entry id in metadata
    // for stage 4 to branch on (a miss leaves the key at 0):
    //   T_PROTO on the protocol: punts LSAs outright, marks greetings in m0.
    //   T_ROUTE on the destination: sets the egress port.
    //   T_CUST on the source: sets the queue, and m2 becomes the customer's
    //   A_BYTES slot.
    // Stage 4 is the byte accounting. A customer packet (no T_PROTO hit)
    // adds its size to its slot, with misses pooled in slot 0. A greeting
    // reads the slot named by its ip_dst, carries the total up in ip_src,
    // and is punted here rather than from the table so this stage gets to
    // run first. Its sender is still known from the payload.
    //
    // A greeting's ip_dst is not an address: `greet` (control.rs) injects
    // the packet with the slot number, 0..=customers, in that field, since
    // the header fields are the only place an injected packet can carry a
    // value the data plane can read. The packet is punted before routing,
    // so the fake destination is never looked up for real. Likewise the
    // reply overwrites ip_src with the 64-bit total, truncated to 32 bits.
    let lookups = "
        stage alu=4 mem=1
            load    r0, ip_proto    # r0 = protocol number (0 customer, 89, 90)
            table   t1, r0 -> m0    # m0 = 1 greeting, 0 otherwise (LSA, report punted)
        stage alu=4 mem=1
            load    r1, ip_dst      # r1 = destination address, or slot if greeting
            table   t2, r1 -> m1    # m1 = route entry id, unused
        stage alu=4 mem=1
            load    r2, ip_src      # r2 = source address
            table   t3, r2 -> m2    # m2 = customer slot 1..=64, 0 if not a customer
        stage alu=4 mem=3
            loadm   r0, m0          # r0 = 1 greeting, 0 otherwise
            const   r1, 0           # r1 = 0
            eq      r2, r0, r1      # r2 = 1 if not a greeting
            bif     r2 -> 8         # customer: skip the greeting block
            load    r3, ip_dst      # r3 = slot the sender asked for
            rread   a0[r3] -> r4    # r4 = byte total of that slot
            store   ip_src, r4      # ip_src = r4 as u32
            punt    89              # PROTO_GREETING
            loadm   r5, m2          # r5 = this packet's slot, 0 if not a customer
            load    r6, size        # r6 = this packet's size in bytes
            rread   a0[r5] -> r7    # r7 = byte total of that slot so far
            add     r7, r7, r6      # r7 = total + this packet
            rwrite  a0[r5], r7      # a0[slot] = r7
        ";
    if CLAMP_TTL_IN_DATAPLANE { format!("{clamp}{lookups}") } else { lookups.to_string() }
}
