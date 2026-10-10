//! What is loaded into the switch itself: three tables, the TinyVM program
//! that reads them, the queue layout on every port, and the drop counts the
//! switch reports back on every timer.
//!
//! Pipeline, per packet:
//!
//! 1. `T_PROTO` (exact, on `ip_proto`) punts advertisements and byte
//!    reports, and marks greetings, which carry on to step 4.
//! 2. `T_ROUTE` (LPM, on `ip_dst`) picks the egress port.
//! 3. `T_CUST` (LPM, on `ip_src`) picks the egress queue: the customer's
//!    class (`classes.rs`). A miss leaves queue 0, which is where acks and
//!    anything not in the contract go.
//! 4. A customer packet adds its size to its customer's slot in `A_BYTES`.
//!    A greeting instead reads the slot its sender asked for (`ip_dst`) into
//!    `ip_src` and is punted, which is how the count reaches the controller.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::OurSwitch;
use crate::classes::{class_queue, queue_specs};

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

/// A route's entry id: the prefix address, with its egress port's key in
/// the low byte. `table` hands the pipeline nothing but the id, so this is
/// how a later stage learns the port the route chose. The address alone
/// already makes the id unique.
pub(crate) fn route_entry_id(addr: u32, port: u16) -> u64 {
    (addr as u64) << 8 | port_key(port)
}

/// A port as the data plane names it: port + 1, so that a route miss (id 0)
/// names no port. Ports count up from 0, plus the app port, 100
/// (src/world.rs:41). One past 254 does not fit the byte and gets 0, the
/// same as no port.
pub(crate) fn port_key(port: u16) -> u64 {
    u8::try_from(port as u32 + 1).map_or(0, u64::from)
}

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

/// Everything the switch is loaded with at the start. T_CUST is filled from
/// the contract here and never touched again; `small_level_bps` decides
/// each customer's class (`classes::small_level`).
pub(crate) fn setup(customers: &[Customer], small_level_bps: u64) -> ProgramSetup {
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
        // The id is the customer's slot in `A_BYTES`: nonzero, so a miss
        // (slot 0) stays distinct. Ids are per table (src/tinyvm.rs:192).
        let queue = wire::QueueIdW(class_queue(c, small_level_bps));
        setup.add_entry(
            T_CUST,
            entry(i as u64 + 1, c.prefix_addr as u64, c.prefix_len, TableAction::SetQueue { queue }),
        );
    }
    setup
}

fn entry(id: u64, key: u64, prefix_len: u8, action: TableAction) -> TableEntry {
    TableEntry { id: wire::EntryIdW(id), key, prefix_len, priority: 0, action }
}

impl OurSwitch {
    /// On the first timer only: give every local port its queues. Until this
    /// lands (2 ms later) each port runs the default single FIFO. The app
    /// port is in `local_ports` too, and gets the same layout. Never sent
    /// again, so no queue is ever rebuilt under a backlog.
    pub(crate) fn configure_queues_once(&mut self, out: &mut Vec<Action>) {
        if self.queues_configured {
            return;
        }
        for &port in &self.local_ports {
            out.push(actions::set_queues(port, Discipline::Drr, queue_specs(self.local_ports.len())));
        }
        self.queues_configured = true;
    }
}

/// What we know about load: each link's capacity, once; per-port,
/// per-queue drops on every timer; our own per-customer byte counts, read
/// back on neighbours' greetings; and every other switch's counts, from
/// the byte reports they flood. Recorded for traffic engineering; nothing
/// reads it yet.
#[derive(Default)]
pub(crate) struct Load {
    /// port -> capacity of its link, bits per second.
    #[allow(dead_code, reason = "for traffic engineering, not written yet (DESIGN.md D11)")]
    pub(crate) port_capacity: BTreeMap<u16, u64>,
    /// port -> (total drops, drops per queue), since the start.
    pub(crate) drops: BTreeMap<u16, (u64, Vec<u64>)>,
    /// `A_BYTES` slot -> (now_ns of the reading, running total truncated to
    /// u32), latest reading only. Deltas between readings use `wrapping_sub`.
    pub(crate) bytes: BTreeMap<u32, (u64, u32)>,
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
            table   t2, r1 -> m1    # m1 = route entry id: prefix << 8 | port + 1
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
