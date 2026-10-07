//! What is loaded into the switch itself: three tables, the TinyVM program
//! that reads them, the queue layout on every port, and the drop counts the
//! switch reports back on every timer.
//!
//! Pipeline, per packet:
//!
//! 1. `T_PROTO` (exact, on `ip_proto`) punts our own control traffic.
//! 2. `T_ROUTE` (LPM, on `ip_dst`) picks the egress port.
//! 3. `T_CUST` (LPM, on `ip_src`) picks the egress queue. A miss leaves
//!    queue 0, which is where acks and anything not in the contract go.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::OurSwitch;

/// Table ids. Ours to choose; they only have to match between
/// `declare_table`, the pipeline text, and the installs.
pub(crate) const T_PROTO: u32 = 1;
pub(crate) const T_ROUTE: u32 = 2;
pub(crate) const T_CUST: u32 = 3;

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

/// Entry ids in T_PROTO. A table miss leaves the result metadata untouched,
/// so 0 is indistinguishable from a miss and is never used.
const ENTRY_GREETING: u64 = 1;
const ENTRY_LSA: u64 = 2;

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
    setup.set_program(text::parse_tiny_program(&pipeline_text()).unwrap());

    for (id, proto) in [(ENTRY_GREETING, PROTO_GREETING), (ENTRY_LSA, PROTO_LSA)] {
        setup.add_entry(
            T_PROTO,
            entry(id, proto as u64, 8, TableAction::Punt { reason: PuntReason::Custom(proto as u32) }),
        );
    }

    for (i, c) in customers.iter().take(CUST_TABLE_MAX).enumerate() {
        // The prefix address is the id, as in T_ROUTE: unique and nonzero
        // for any real prefix. Ids are per table (src/tinyvm.rs:192).
        let queue = wire::QueueIdW(customer_queue(i));
        setup.add_entry(
            T_CUST,
            entry(c.prefix_addr as u64, c.prefix_addr as u64, c.prefix_len, TableAction::SetQueue { queue }),
        );
    }
    setup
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
fn queue_specs(customers: usize) -> Vec<QueueSpec> {
    let n = customers.min(MAX_QUEUES - Q_FIRST_CUSTOMER as usize);
    let mut specs = vec![QueueSpec::new(CTRL_QUEUE_CAP).weight(CTRL_QUEUE_WEIGHT)];
    specs.extend((0..n).map(|_| QueueSpec::new(CUST_QUEUE_CAP).weight(CUST_QUEUE_WEIGHT)));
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
            out.push(actions::set_queues(port, Discipline::Drr, queue_specs(self.customers.len())));
        }
        self.queues_configured = true;
    }
}

/// What the switch tells us about load: each link's capacity, once, and
/// per-port, per-queue drops on every timer. Recorded for traffic
/// engineering; nothing reads it yet.
#[derive(Default)]
pub(crate) struct Load {
    /// port -> capacity of its link, bits per second.
    #[allow(dead_code, reason = "for traffic engineering, not written yet (DESIGN.md D11)")]
    pub(crate) port_capacity: BTreeMap<u16, u64>,
    /// port -> (total drops, drops per queue), since the start.
    pub(crate) drops: BTreeMap<u16, (u64, Vec<u64>)>,
}

impl Load {
    pub(crate) fn new(ports: &[u16], capacity_bps: &[u64]) -> Self {
        Self {
            port_capacity: ports.iter().copied().zip(capacity_bps.iter().copied()).collect(),
            drops: BTreeMap::new(),
        }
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
fn pipeline_text() -> String {
    let clamp = "
        stage alu=4 mem=0
            load    r0, ttl
            const   r1, 64
            const   r4, 0
            lt      r2, r1, r0      # 64 < ttl
            eq      r3, r2, r4      # ttl <= 64
            bif     r3 -> 7         # already in range, leave it alone
            store   ttl, r1
            noop
        ";
    let lookups = "
        stage alu=4 mem=1
            load    r0, ip_proto
            table   t1, r0 -> m0
        stage alu=4 mem=1
            load    r1, ip_dst
            table   t2, r1 -> m1
        stage alu=4 mem=1
            load    r2, ip_src
            table   t3, r2 -> m2
        ";
    if CLAMP_TTL_IN_DATAPLANE { format!("{clamp}{lookups}") } else { lookups.to_string() }
}
