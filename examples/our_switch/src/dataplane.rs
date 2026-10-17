//! What is loaded into the switch itself: three tables, the TinyVM program
//! that reads them, the queue layout on every port, and the drop counts the
//! switch reports back on every timer.
//!
//! Pipeline, per packet:
//!
//! 1. `T_PROTO` (exact, on `ip_proto`) punts advertisements and byte
//!    reports, and marks greetings, which carry on to step 4.
//! 2. `T_CUST` (LPM, on `ip_src`) picks the egress queue. A miss leaves
//!    queue 0, which is where acks and anything not in the contract go.
//! 3. At the customer's own switch, once its path is confirmed, the T_CUST
//!    entry id carries a path tag, written into the packet's ToS byte.
//!    Then `T_ROUTE` (LPM, on the destination /24 with the tag in the low
//!    byte) picks the egress port: a tagged packet matches its path's /32,
//!    an untagged one the /24 shortest route (PLAN_TE.md T4a, T4b).
//! 4. A customer packet adds its size to its customer's slot in `A_BYTES`
//!    and records its destination in a second slot range. A greeting
//!    instead reads the slot its sender asked for (`ip_dst`) into `ip_src`
//!    and is punted, which is how both reach the controller.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::OurSwitch;

/// Table ids. Ours to choose; they only have to match between
/// `declare_table`, the pipeline text, and the installs.
pub(crate) const T_PROTO: u32 = 1;
pub(crate) const T_ROUTE: u32 = 2;
pub(crate) const T_CUST: u32 = 3;

/// Register array of running byte totals. Slot `i + 1` is customer `i` in
/// contract order (its T_CUST entry id); slot 0 collects every T_CUST miss.
/// Slot `DEST_SLOT_OFFSET + s` holds the last destination address customer
/// slot `s` sent to (PLAN_TE.md T6): one array, because a stage may touch
/// only one memory resource (src/tinyvm.rs:423).
pub(crate) const A_BYTES: u32 = 0;
pub(crate) const DEST_SLOT_OFFSET: u32 = CUST_TABLE_MAX as u32 + 1;

/// The declared size of the route table, and the ceiling the simulator
/// enforces per table. `compute_desired` trims to this, because a full table
/// refuses installs silently (`let _ = t.install(entry)` in src/switch.rs).
pub(crate) const ROUTE_TABLE_MAX: usize = 1024;

/// The declared size of T_CUST: one entry per contract row.
///
/// The data plane recovers a slot from a tagged entry id with `& 63`, so
/// a 64th customer (slot 64) would count into the miss bucket and could not
/// be tagged; `TAGGABLE_SLOTS` keeps it on its shortest path. Every
/// practice world has six customers or fewer.
const CUST_TABLE_MAX: usize = 64;
pub(crate) const TAGGABLE_SLOTS: u8 = 63;

/// The T_CUST entry id for customer `slot` once its path is confirmed:
/// `slot + 64`, one fixed tag per customer, since a path never changes
/// (PLAN_TE.md T4a). It is also the tag itself, and the low byte of the
/// path's /32 route key. Untagged, the id is plain `slot` (< 64).
pub(crate) fn tag_id(slot: u8) -> u64 {
    slot as u64 + 64
}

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
/// queue 0. Customer `i`, in contract order, gets queue
/// `Q_FIRST_CUSTOMER + i`, so no two customers -- and in particular no AIMD
/// sender and no rate-matching sender -- ever share one.
const Q_CONTROL: u16 = 0;
const Q_FIRST_CUSTOMER: u16 = 1;
const _: () = assert!(Q_CONTROL == 0 && Q_FIRST_CUSTOMER == Q_CONTROL + 1);

/// The simulator honours this many queues per port and ignores the rest
/// (`MAX_QUEUES_PER_PORT`, src/switch.rs:13). Customers past the 15th share
/// the last queue rather than fall into the control queue.
const MAX_QUEUES: usize = 16;

/// Queue depths, in full-size packets (1000 B). Drop-tail only. Four per
/// queue keeps one congested port at 4 + 4 x customers -- 24 packets for
/// five customers -- inside the 40-packet switch pool.
pub(crate) const CTRL_QUEUE_CAP: u32 = 4;
pub(crate) const CUST_QUEUE_CAP: u32 = 4;
/// A customer with no rate limit (steam) is an AIMD download: it only slows
/// down on a drop, and the first graded second after an Amazon burst ends
/// is where a halved download meets a fair share that just doubled (DESIGN
/// section 17, attempt 2). Twice the depth halves it less often. A download
/// does not mind the extra 16 ms of queueing; nobody else's queue changes.
pub(crate) const UNLIMITED_QUEUE_CAP: u32 = 8;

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
    setup.declare_register_array(A_BYTES, 2 * DEST_SLOT_OFFSET);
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
        // The id is the customer's slot in `A_BYTES`: nonzero, so a miss
        // (slot 0) stays distinct. Ids are per table (src/tinyvm.rs:192).
        setup.add_entry(T_CUST, cust_entry(i, c, i as u64 + 1));
    }
    setup
}

/// Customer `i`'s T_CUST entry under entry id `id`: its slot, or its slot
/// plus a path tag once its owner has confirmed a path.
pub(crate) fn cust_entry(i: usize, c: &Customer, id: u64) -> TableEntry {
    let queue = wire::QueueIdW(customer_queue(i));
    entry(id, c.prefix_addr as u64, c.prefix_len, TableAction::SetQueue { queue })
}

fn entry(id: u64, key: u64, prefix_len: u8, action: TableAction) -> TableEntry {
    TableEntry { id: wire::EntryIdW(id), key, prefix_len, priority: 0, action }
}

/// The queue customer `i` (contract order) joins. Past the last queue the
/// simulator honours, customers share that last queue -- never queue 0.
pub(crate) fn customer_queue(i: usize) -> u16 {
    (Q_FIRST_CUSTOMER as usize + i).min(MAX_QUEUES - 1) as u16
}

/// The queue list every port gets: control first, then one per customer in
/// contract order, cut at what the simulator honours.
fn queue_specs(customers: &[Customer]) -> Vec<QueueSpec> {
    let n = customers.len().min(MAX_QUEUES - Q_FIRST_CUSTOMER as usize);
    let mut specs = vec![QueueSpec::new(CTRL_QUEUE_CAP).weight(CTRL_QUEUE_WEIGHT)];
    specs.extend(customers[..n].iter().map(|c| {
        let cap = if c.ask_bps.is_none() { UNLIMITED_QUEUE_CAP } else { CUST_QUEUE_CAP };
        QueueSpec::new(cap).weight(CUST_QUEUE_WEIGHT)
    }));
    specs
}

impl OurSwitch {
    /// On the first timer only: give every local port its queues. Until this
    /// lands (2 ms later) each port runs the default single FIFO. The app
    /// port is in `local_ports` too, and gets the same layout.
    pub(crate) fn configure_queues_once(&mut self, out: &mut Vec<Action>) {
        if self.queues_configured {
            return;
        }
        for &port in &self.local_ports {
            out.push(actions::set_queues(port, Discipline::Drr, queue_specs(&self.customers)));
        }
        self.queues_configured = true;
    }
}

/// What we know about load: each link's capacity, once; per-port,
/// per-queue drops on every timer; our own per-customer byte counts and
/// destinations, read back on neighbours' greetings; and every other
/// switch's counts, from the byte reports they flood. Capacities and
/// destinations feed the path placement; drops and counts are unread.
#[derive(Default)]
pub(crate) struct Load {
    /// port -> capacity of its link, bits per second.
    pub(crate) port_capacity: BTreeMap<u16, u64>,
    /// port -> (total drops, drops per queue), since the start.
    pub(crate) drops: BTreeMap<u16, (u64, Vec<u64>)>,
    /// `A_BYTES` slot -> (now_ns of the reading, running total truncated to
    /// u32), latest reading only. Deltas between readings use `wrapping_sub`.
    pub(crate) bytes: BTreeMap<u32, (u64, u32)>,
    /// Customer slot -> the /24 its last packet through here went to.
    pub(crate) dest: BTreeMap<u32, u32>,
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
            dest: BTreeMap::new(),
            reports: BTreeMap::new(),
        }
    }

    /// Keep one greeting's byte count: the latest reading of `slot` wins.
    pub(crate) fn record_bytes(&mut self, slot: u32, now_ns: u64, total: u32) {
        self.bytes.insert(slot, (now_ns, total));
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
    //   T_CUST on the source: sets the queue, and m2 becomes the customer's
    //   entry id -- its A_BYTES slot, plus 64 once tagged.
    //   T_ROUTE on the destination and the tag: sets the egress port.
    //
    // T_CUST runs before T_ROUTE so the customer's own switch tags the
    // packet before its own route lookup: tagged after, its first hop would
    // follow the /24 shortest route, not the placed path. The tag is
    // written only where the entry id is 64 or more, which is only at the
    // owner (PLAN_TE.md T4a); every other switch reads the tag it was given.
    //
    // The tag lives in the IPv4 ToS byte, which the SDK calls `ip_dscp`
    // (DSCP proper is its top 6 bits; the simulator stores all 8). The
    // route key is the destination /24 with the tag in its host byte: a
    // path's /32 entry matches only packets carrying that tag, and an
    // untagged packet (ToS 0) matches the /24 as before. `ip_dst` itself is
    // never rewritten, because the scorer attributes a packet to its flow
    // by exact destination address (src/score.rs:326).
    //
    // Stage 4 is the byte accounting. A customer packet (no T_PROTO hit)
    // adds its size to its slot (`m2 & 63`, misses pooled in slot 0), and
    // writes its destination address into slot + 65, where a greeting can
    // read it out like a count. A greeting reads the slot named by its
    // ip_dst, carries the value up in ip_src, and is punted here rather
    // than from the table so this stage gets to run first. Its sender is
    // still known from the payload.
    //
    // A greeting's ip_dst is not an address: `greet` (control.rs) injects
    // the packet with the slot number, 0..=customers or 65..=65+customers,
    // in that field, since the header fields are the only place an injected
    // packet can carry a value the data plane can read. The packet is
    // punted before it can be forwarded, and its fake destination keys
    // T_ROUTE as 0, which no entry matches. Likewise the reply overwrites
    // ip_src with the 64-bit value, truncated to 32 bits.
    //
    // Budgets, counted from the text: stage 3 has 5 ALU ops (2 const, lt,
    // and, or) and one table; stage 4 has 7 ALU ops (3 const, eq, and, 2
    // add) and 4 accesses to a0, the greeting branch included.
    let lookups = "
        stage alu=4 mem=1
            load    r0, ip_proto    # r0 = protocol number (0 customer, 89, 90)
            table   t1, r0 -> m0    # m0 = 1 greeting, 0 otherwise (LSA, report punted)
        stage alu=0 mem=1
            load    r0, ip_src      # r0 = source address
            table   t3, r0 -> m2    # m2 = customer slot 1..=64 (+ 64 if tagged), 0 if not a customer
        stage alu=5 mem=1
            loadm   r0, m2          # r0 = T_CUST entry id
            const   r1, 64          # r1 = the first tagged id
            lt      r2, r0, r1      # r2 = 1 if untagged here (transit, or no confirmed path)
            bif     r2 -> 5         # untagged: leave the ToS byte alone
            store   dscp, r0        # tag = entry id, written by the owner only
            load    r3, ip_dst      # r3 = destination address, or slot if greeting
            const   r4, 0xFFFFFF00  # r4 = /24 mask
            and     r3, r3, r4      # r3 = destination /24
            load    r5, dscp        # r5 = tag, 0 if untagged
            or      r3, r3, r5      # r3 = /24 | tag
            table   t2, r3 -> m1    # m1 = route entry id, unused
        stage alu=7 mem=4
            loadm   r0, m0          # r0 = 1 greeting, 0 otherwise
            const   r1, 0           # r1 = 0
            eq      r2, r0, r1      # r2 = 1 if not a greeting
            bif     r2 -> 8         # customer: skip the greeting block
            load    r3, ip_dst      # r3 = slot the sender asked for
            rread   a0[r3] -> r4    # r4 = byte total or destination in that slot
            store   ip_src, r4      # ip_src = r4 as u32
            punt    89              # PROTO_GREETING
            loadm   r5, m2          # r5 = T_CUST entry id, 0 if not a customer
            const   r8, 63          # r8 = mask off the tag
            and     r5, r5, r8      # r5 = this packet's slot
            load    r6, size        # r6 = this packet's size in bytes
            rread   a0[r5] -> r7    # r7 = byte total of that slot so far
            add     r7, r7, r6      # r7 = total + this packet
            rwrite  a0[r5], r7      # a0[slot] = r7
            const   r9, 65          # r9 = DEST_SLOT_OFFSET
            add     r9, r5, r9      # r9 = slot + 65
            load    r10, ip_dst     # r10 = destination address
            rwrite  a0[r9], r10     # a0[slot + 65] = destination
        ";
    const _: () = assert!(DEST_SLOT_OFFSET == 65 && TAGGABLE_SLOTS == 63);
    if CLAMP_TTL_IN_DATAPLANE { format!("{clamp}{lookups}") } else { lookups.to_string() }
}
