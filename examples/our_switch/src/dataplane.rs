//! What is loaded into the switch itself: three tables, the TinyVM program
//! that reads them, the queue layout on every port, and the drop counts the
//! switch reports back on every timer.
//!
//! Pipeline, per packet:
//!
//! 1. `T_PROTO` (exact, on `ip_proto`) punts advertisements and byte
//!    reports, and marks greetings, which carry on to step 6.
//! 2. `T_ROUTE` (LPM, on `ip_dst`) picks the egress port.
//! 3. `T_CUST` (LPM, on `ip_src`) picks the egress queue: the customer's
//!    class (`classes.rs`). A miss leaves queue 0, which is where acks and
//!    anything not in the contract go.
//! 4. `T_LINE` (exact, on the egress port's key) loads that port's line:
//!    what one customer at the fair rate may have sent through it so far,
//!    and, under a second key, its green line: the same at 3/4 of the
//!    floor.
//!    A greeting looks up its sender instead, which finds the line of the
//!    port it came in on.
//! 5. A customer packet adds its size to its customer's slot in `A_BYTES`.
//!    A greeting instead reads the slot its sender asked for (`ip_dst`) into
//!    `ip_src`, and the slot into `ip_ttl`.
//! 6. The policer: a customer more than a burst past the line is dropped
//!    (`fairrate.rs`). Its bytes on each port are kept in `A_TOKENS`, and
//!    each port's admitted total next to them. A greeting reads its port's
//!    total into `ip_dst` and is punted, which is how both counts reach the
//!    controller. What the policer lets through is marked: green while the
//!    customer is within a burst of the port's green line, which goes to
//!    the every-visit queue of its law, else yellow, which goes to the big
//!    queue of its law.

use std::collections::BTreeMap;
use switch_program_sdk::*;

use crate::OurSwitch;
use crate::classes::{Q_BIG_AIMD, Q_BIG_RM, Q_SMALL_AIMD, Q_SMALL_RM, class_queue, queue_specs};
use crate::control::control_address;
use crate::fairrate::MAX_LINES;

/// Table ids. Ours to choose; they only have to match between
/// `declare_table`, the pipeline text, and the installs.
pub(crate) const T_PROTO: u32 = 1;
pub(crate) const T_ROUTE: u32 = 2;
pub(crate) const T_CUST: u32 = 3;
pub(crate) const T_LINE: u32 = 4;

/// Register array of running byte totals. Slot `i + 1` is customer `i` in
/// contract order (its T_CUST entry id); slot 0 collects every T_CUST miss.
pub(crate) const A_BYTES: u32 = 0;

/// Register array of where each customer stands on each port, in bytes:
/// slot `customer * 16 + line`, with the customer as in `A_BYTES` and the
/// line as T_LINE's entry id (1..=15). Each port's line moves on its own,
/// so a customer keeps one standing per port. Customer 0 is never policed,
/// so its slots `line` hold each port's admitted bytes instead. The
/// standings against the green lines follow, from `GREEN_OFFSET`.
pub(crate) const A_TOKENS: u32 = 1;
const LINES_PER_CUSTOMER: u32 = 16;

/// The metadata keys T_LINE's actions write the line and the green line
/// into.
pub(crate) const M_LINE: u32 = 4;
pub(crate) const M_GREEN: u32 = 6;

/// Where a customer's green standing sits in `A_TOKENS`: its line slot plus
/// this, past every line slot.
pub(crate) const GREEN_OFFSET: u32 = (CUST_TABLE_MAX as u32 + 1) * LINES_PER_CUSTOMER;

/// A T_CUST entry id is the customer's slot, plus this bit for a
/// rate-matching sender, so the marker can pick the queue of its law.
pub(crate) const RM_BIT: u64 = 128;
const _: () = assert!(CUST_TABLE_MAX < RM_BIT as usize);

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
const _: () = assert!(MAX_LINES < LINES_PER_CUSTOMER as usize);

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
/// each customer's class (`classes::small_level`). T_LINE starts empty, so
/// nothing is policed until the first timer installs the lines.
pub(crate) fn setup(customers: &[Customer], small_level_bps: u64, burst_bytes: u64, green_burst_bytes: u64) -> ProgramSetup {
    let mut setup = ProgramSetup::new();
    setup.declare_table(T_PROTO, MatchKind::Exact, 8);
    setup.declare_table(T_ROUTE, MatchKind::Lpm, ROUTE_TABLE_MAX as u32);
    setup.declare_table(T_CUST, MatchKind::Lpm, CUST_TABLE_MAX as u32);
    setup.declare_table(T_LINE, MatchKind::Exact, 3 * MAX_LINES as u32);
    setup.declare_register_array(A_BYTES, CUST_TABLE_MAX as u32 + 1);
    setup.declare_register_array(A_TOKENS, 2 * GREEN_OFFSET);
    setup.set_program(text::parse_tiny_program(&pipeline_text(burst_bytes, green_burst_bytes)).unwrap());

    // A greeting must not end the pipeline here, so it gets a no-op
    // `SetMeta` (the entry id lands in m0 anyway) and stage 6 punts it.
    let greeting = TableAction::SetMeta { key: wire::MetaKeyW(0), value: ENTRY_GREETING };
    setup.add_entry(T_PROTO, entry(ENTRY_GREETING, PROTO_GREETING as u64, 8, greeting));
    // Everything else of ours is punted right here. It must not reach
    // stages 4 to 6, which take any T_PROTO hit for a greeting.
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
            entry(cust_entry_id(i, c.cca), c.prefix_addr as u64, c.prefix_len, TableAction::SetQueue { queue }),
        );
    }
    setup
}

/// Customer `index` (contract order)'s T_CUST entry id: its slot, with
/// `RM_BIT` for a rate-matching, fixed-rate, or undisclosed sender.
pub(crate) fn cust_entry_id(index: usize, cca: Cca) -> u64 {
    let law = match cca {
        Cca::Aimd => 0,
        Cca::RateMatch | Cca::Fixed | Cca::Withheld => RM_BIT,
    };
    index as u64 + 1 + law
}

fn entry(id: u64, key: u64, prefix_len: u8, action: TableAction) -> TableEntry {
    TableEntry { id: wire::EntryIdW(id), key, prefix_len, priority: 0, action }
}

/// Port `port`'s T_LINE entry: `line_bytes` into `M_LINE`, under id
/// `line_index`, which the policer adds to the customer's token slot.
pub(crate) fn line_entry(line_index: u64, port: u16, line_bytes: u64) -> TableEntry {
    let action = TableAction::SetMeta { key: wire::MetaKeyW(M_LINE), value: line_bytes };
    entry(line_index, port_key(port), 0, action)
}

/// The id of port `port`'s green line entry: 32 past the line.
pub(crate) fn green_entry_id(line_index: u64) -> u64 {
    2 * LINES_PER_CUSTOMER as u64 + line_index
}

/// Port `port`'s green line: `green_bytes` into `M_GREEN`, keyed on the
/// port key with bit 8 set, which no port key and no address reaches.
pub(crate) fn green_entry(line_index: u64, port: u16, green_bytes: u64) -> TableEntry {
    let action = TableAction::SetMeta { key: wire::MetaKeyW(M_GREEN), value: green_bytes };
    entry(green_entry_id(line_index), port_key(port) | GREEN_KEY_BIT, 0, action)
}
const GREEN_KEY_BIT: u64 = 256;

/// The id of the readout entry for line `line_index`: 16 past the line,
/// so that `id & 15` is the line again.
pub(crate) fn readout_entry_id(line_index: u64) -> u64 {
    LINES_PER_CUSTOMER as u64 + line_index
}

/// The T_LINE entry that maps greetings from `neighbour` to line
/// `line_index`, the line of the port it is on. Keyed on the address the
/// neighbour greets from, which no port key reaches. Its `SetMeta` is only
/// there because every entry needs an action.
pub(crate) fn readout_entry(line_index: u64, neighbour: u32) -> TableEntry {
    let action = TableAction::SetMeta { key: wire::MetaKeyW(M_LINE), value: 0 };
    entry(readout_entry_id(line_index), control_address(neighbour) as u64, 0, action)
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
/// The policer makes six stages, two past the four every program pays for
/// anyway (docs/LIMITS.md:90): 200 ns more per packet. Budgets count every
/// instruction in the stage, both branches together (src/tinyvm.rs:416-419).
/// `burst_bytes` is the bucket depth (`fairrate::burst_bytes`).
fn pipeline_text(burst_bytes: u64, green_burst_bytes: u64) -> String {
    // TinyVM notation, for readers who know assembly but not this VM:
    //   r0..     scratch registers, u64, zeroed at the start of every stage.
    //   m0..     per-packet metadata, also u64, starting at 0 and kept across
    //            stages. `loadm`/`storem` move it to and from registers.
    //   load/store  read or write a packet header field by name (ttl, ip_src,
    //            ip_dst, ip_proto, size, ...). Stores truncate to the field.
    //   tN       match-action table N (our T_PROTO, T_ROUTE, T_CUST, T_LINE).
    //            `table tN, rKey -> mX` looks the key up, runs the matching
    //            entry's action (set egress, set queue, punt, ...) and writes
    //            the entry id into mX. On a miss mX is left alone.
    //   aN       register array N, a u64 array in switch memory that outlives
    //            the packet. `rread aN[rIdx] -> rDst` and `rwrite aN[rIdx], rSrc`
    //            index it; out of range reads 0 and writes nothing.
    //   bif r -> K  branch to instruction K of this stage if r != 0. Forward
    //            only, so there are no loops.
    //   lt rD, rA, rB  rD = 1 if rA < rB else 0, unsigned; `eq` likewise.
    //   punt N   stop and hand the packet to the controller with reason N.
    //   drop     stop and discard the packet ("dropped by program").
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
    // for the later stages to branch on (a miss leaves the key at 0):
    //   T_PROTO on the protocol: punts LSAs outright, marks greetings in m0.
    //   T_ROUTE on the destination: sets the egress port.
    //   T_CUST on the source: sets the queue, and m2 becomes the customer's
    //   A_BYTES slot.
    // Metadata rides along with the packet from switch to switch
    // (src/packet.rs), so every key read here is zeroed first; otherwise a
    // miss here, say in T_LINE's delete-install gap, reads the last switch's.
    let lookups = "
        stage alu=4 mem=1
            const   r1, 0           # r1 = 0
            storem  m0, r1          # clear what the last switch left
            storem  m1, r1
            storem  m2, r1
            storem  m3, r1
            storem  m4, r1
            storem  m6, r1
            load    r0, ip_proto    # r0 = protocol number (0 customer, 89, 90)
            table   t1, r0 -> m0    # m0 = 1 greeting, 0 otherwise (LSA, report punted)
        stage alu=4 mem=1
            load    r1, ip_dst      # r1 = destination address, or slot if greeting
            table   t2, r1 -> m1    # m1 = route entry id: prefix << 8 | port + 1
        stage alu=4 mem=1
            load    r2, ip_src      # r2 = source address
            table   t3, r2 -> m2    # m2 = customer slot 1..=64 (+128 if RM), 0 if not a customer
        ";
    // Stage 4 finds the line of the port T_ROUTE chose, from the port key
    // in the low byte of the route's entry id (`route_entry_id`). A route
    // miss gives key 0, which no line has. A greeting looks up its sender's
    // address instead, which the controller maps to the line of the port
    // that sender is on (`readout_entry`), under id 16 + line. A customer
    // packet then looks up the port's green line too, under the port key
    // with bit 8 set (`green_entry`).
    //
    // Stage 5 is the byte accounting. A customer packet (no T_PROTO hit)
    // adds its size to its slot (the T_CUST id without the law bit), with
    // misses pooled in slot 0. A greeting
    // reads the slot named by its ip_dst, carries the total up in ip_src
    // and the slot in ttl. Its sender is still known from the payload.
    //
    // A greeting's ip_dst is not an address: `greet` (control.rs) injects
    // the packet with the slot number, 0..=customers, in that field, since
    // the header fields are the only place an injected packet can carry a
    // value the data plane can read. The packet is punted before it is
    // forwarded, so the fake destination is never used for real. Likewise
    // the reply overwrites ip_src with the 64-bit total, truncated to 32
    // bits, and ip_dst with the port's (stage 6). Stage 4 reads ip_src
    // before stage 5 overwrites it.
    let accounting = "
        stage alu=4 mem=2
            loadm   r0, m0          # r0 = 1 greeting, 0 otherwise
            load    r1, ip_src      # r1 = the greeting's sender address
            bif     r0 -> 6         # greeting: look its sender up
            loadm   r2, m1          # r2 = route entry id, 0 on a miss
            const   r3, 255         # r3 = low byte mask
            and     r1, r2, r3      # r1 = egress port + 1, 0 if none
            table   t4, r1 -> m3    # m3 = line id (16 + line for a greeting), m4 = line L; a miss leaves both 0
            bif     r0 -> 11        # greeting: no green line
            const   r4, 256         # r4 = the green key bit
            or      r1, r1, r4      # r1 = the port's green key
            table   t4, r1 -> m5    # m6 = green line G; a miss leaves it 0
            noop                    # branch target
        stage alu=5 mem=3
            loadm   r0, m0          # r0 = 1 greeting, 0 otherwise
            const   r1, 0           # r1 = 0
            eq      r2, r0, r1      # r2 = 1 if not a greeting
            bif     r2 -> 9         # customer: skip the greeting block
            load    r3, ip_dst      # r3 = slot the sender asked for
            rread   a0[r3] -> r4    # r4 = byte total of that slot
            store   ip_src, r4      # ip_src = r4 as u32
            store   ttl, r3         # ttl = the slot, for the controller to file it under
            bif     r0 -> 16        # greeting: done here
            loadm   r5, m2          # r5 = T_CUST id, 0 if not a customer
            const   r8, 127         # r8 = slot mask
            and     r5, r5, r8      # r5 = this packet's slot
            load    r6, size        # r6 = this packet's size in bytes
            rread   a0[r5] -> r7    # r7 = byte total of that slot so far
            add     r7, r7, r6      # r7 = total + this packet
            rwrite  a0[r5], r7      # a0[slot] = r7
            noop                    # branch target
        ";
    // Stage 6 is a token bucket per customer per port, kept as a position
    // V on the line's scale: tokens = L + burst - V. A packet is let
    // through, and V moves on by its size, while V stays within the burst
    // of the line; past that it is dropped and V stays put. A customer
    // behind the line (idle, or new here) starts again from it with a full
    // bucket. Acks and our own traffic (slot 0) and ports with no line
    // (m3 = 0) are never policed. What is let through is also added to the
    // port's total in a1[line], which a greeting reads back (16 + line,
    // masked to the line; a miss reads a1[0], never written, so 0).
    //
    // A packet let through is then marked against a second bucket, W on
    // the green line G, kept GREEN_OFFSET further on in a1. Within it, it
    // is green: it moves W on and goes to the every-visit queue of its law
    // (q1, q2). Past it, it is yellow: W stays put and it goes to the big
    // queue of its law (q3, q4). What the policer dropped is red. The law
    // is the T_CUST id's RM_BIT.
    let policer = format!(
        "
        stage alu=28 mem=7
            loadm   r0, m0          # r0 = 1 greeting, 0 otherwise
            bif     r0 -> 56        # greeting: read the port's total
            loadm   r1, m2          # r1 = T_CUST id: slot, +128 if RM; 0 if not a customer
            loadm   r2, m3          # r2 = line id, 0 if the port has no line
            const   r3, 0           # r3 = 0
            eq      r4, r1, r3      # r4 = 1 if not a customer
            bif     r4 -> 62        # not a customer: never policed
            eq      r4, r2, r3      # r4 = 1 if no line
            bif     r4 -> 62        # no line: not policed
            const   r4, 127         # r4 = slot mask
            and     r5, r1, r4      # r5 = slot
            sub     r13, r1, r5     # r13 = 128 if RM, 0 if AIMD
            add     r5, r5, r5      # r5 = slot * 2
            add     r5, r5, r5      # r5 = slot * 4
            add     r5, r5, r5      # r5 = slot * 8
            add     r5, r5, r5      # r5 = slot * 16
            add     r5, r5, r2      # r5 = slot * 16 + line: this customer on this port
            rread   a1[r5] -> r6    # r6 = V
            loadm   r7, m4          # r7 = L
            lt      r8, r7, r6      # r8 = 1 if V is ahead of the line
            bif     r8 -> 22        # ahead: keep V
            add     r6, r7, r3      # behind: V = L, a full bucket
            load    r9, size        # r9 = this packet's size in bytes
            add     r6, r6, r9      # r6 = V + this packet
            const   r10, {limit}    # r10 = burst + 1
            add     r10, r7, r10    # r10 = L + burst + 1
            lt      r11, r6, r10    # r11 = 1 if V <= L + burst
            bif     r11 -> 29       # within the burst: let it through
            drop                    # red: drop, V unchanged
            rwrite  a1[r5], r6      # a1[slot * 16 + line] = V
            rread   a1[r2] -> r12   # r12 = bytes let out of this port so far
            add     r12, r12, r9    # r12 = that + this packet
            rwrite  a1[r2], r12     # a1[line] = r12
            const   r14, {green_offset} # r14 = where the green standings start
            add     r5, r5, r14     # r5 = this customer's green slot on this port
            rread   a1[r5] -> r6    # r6 = W
            loadm   r7, m6          # r7 = G
            lt      r8, r7, r6      # r8 = 1 if W is ahead of the green line
            bif     r8 -> 40        # ahead: keep W
            add     r6, r7, r3      # behind: W = G, a full bucket
            add     r6, r6, r9      # r6 = W + this packet
            const   r10, {green_limit} # r10 = green burst + 1
            add     r10, r7, r10    # r10 = G + green burst + 1
            lt      r11, r6, r10    # r11 = 1 if W <= G + green burst
            bif     r11 -> 50       # green
            bif     r13 -> 48       # yellow, rate-matching
            queue   {q_big_aimd}    # yellow, AIMD
            bif     r9 -> 62        # done (r9, the size, is nonzero)
            queue   {q_big_rm}
            bif     r9 -> 62        # done
            rwrite  a1[r5], r6      # green: a1[green slot] = W
            bif     r13 -> 54       # green, rate-matching
            queue   {q_small_aimd}  # green, AIMD
            bif     r9 -> 62        # done
            queue   {q_small_rm}
            bif     r9 -> 62        # done
            loadm   r13, m3         # r13 = 16 + line of the greeting's port, 0 on a miss
            const   r14, 15         # r14 = line mask
            and     r13, r13, r14   # r13 = line, 0 on a miss
            rread   a1[r13] -> r15  # r15 = bytes let out of that port so far
            store   ip_dst, r15     # ip_dst = r15 as u32
            punt    89              # PROTO_GREETING
            noop                    # branch target
        ",
        limit = burst_bytes + 1,
        green_offset = GREEN_OFFSET,
        green_limit = green_burst_bytes + 1,
        q_big_aimd = Q_BIG_AIMD,
        q_big_rm = Q_BIG_RM,
        q_small_aimd = Q_SMALL_AIMD,
        q_small_rm = Q_SMALL_RM,
    );
    let body = format!("{lookups}{accounting}{policer}");
    if CLAMP_TTL_IN_DATAPLANE { format!("{clamp}{body}") } else { body }
}
