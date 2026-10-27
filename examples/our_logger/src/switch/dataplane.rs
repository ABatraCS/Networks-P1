//! The data plane: the program every packet runs through.
//!
//! **Traffic, per customer, TCP / UDP / other / ack, per second.** The data
//! plane counts every customer packet once, at the switch where it enters
//! the network: a packet on a host port (`ingress_port >= 100`) is looked
//! up by `ip_src` in a table built from the customer list, which hands back
//! a base of `(k + 1) * 4` for customer `k`. Base plus the packet's class
//! (0 other, 1 TCP, 2 UDP, 3 ack) is the slot in two counter arrays,
//! packets and bytes. An ack is looked up by `ip_dst` instead, so it is
//! credited to the customer it acknowledges, at the switch its receiver
//! sits on. A source in no customer's range lands in slots 0..4. A packet
//! with no sequence number is counted apart, in a second copy of the
//! slots. The controller diffs the counters every second and reports the
//! slots that moved. Every timer carries the counters, and a timer's input
//! must fit in 4096 bytes, so the arrays stay small: 128 slots each.
//!
//! **New connections, per customer, per second.** A data packet from a host
//! whose (source, destination) pair this switch has never seen is a new
//! connection. A register of 4096 slots, indexed by a mix of the two
//! addresses, remembers the pairs seen; a new one bumps a counter for its
//! customer and is punted, so the controller learns both addresses. It
//! costs one punt per connection, never one per packet. A scanner opens
//! one per address it reaches; a stream to its peer, one in all.
//!
//! Keepalives and reports are punted to the controller too. The harness
//! forwards everything.

use switch_program_sdk::*;

use crate::log::record::{CLASSES, CLASS_ACK};
use crate::log::report::PROTO_REPORT;

/// Hosts attach at port 100 and up; switch-to-switch ports are below.
pub const APP_PORT: u16 = 100;
/// Customers the counters have room for; block 0 is kept for sources in
/// no range.
pub const MAX_CUSTOMERS: usize = 15;
const KIND_ACK: u64 = 4;
/// A packet with no sequence number (`seq` reads 0) is counted in a second
/// copy of the slots, this far up, and its cells carry `UNNUMBERED_BIT` in
/// `class`. Customers number every packet, TCP and UDP, from 0, so a flow's
/// first packet lands here too; planted traffic is never numbered.
pub const UNNUMBERED_OFFSET: u32 = (MAX_CUSTOMERS as u32 + 1) * CLASSES;
pub const SLOTS: u32 = 2 * UNNUMBERED_OFFSET;
const T_CUST: u32 = 1;
pub const C_PKTS: u32 = 1;
pub const C_BYTES: u32 = 2;
/// New connections per customer, indexed by the customer's base.
pub const C_NEW: u32 = 3;
/// Every (source, destination) pair seen, one slot each (or shared, by
/// chance). Never cleared: a pair is new once per run.
const R_SEEN: u32 = 1;
const SEEN_MASK: u32 = 0xFFF;
/// Mixed into the destination before the add, so A->B and B->A differ.
const PAIR_MIX: u32 = 0xA5A;
pub const PUNT_NEW_PAIR: u32 = 3;
/// Packet metadata shared between stages.
const M_BASE: u32 = 10;
const M_EDGE: u32 = 11;
const M_IDX: u32 = 12;
const M_HIT: u32 = 13;
const M_ACK: u32 = 14;
const M_NEW: u32 = 15;

/// The table, counters, register and program for `customers`, at most
/// `MAX_CUSTOMERS` ranges in the order `cust - 1` indexes.
pub fn setup(customers: &[(u32, u8)]) -> ProgramSetup {
    let mut setup = ProgramSetup::new();
    setup.declare_table(T_CUST, MatchKind::Lpm, MAX_CUSTOMERS as u32);
    for (k, (addr, len)) in customers.iter().enumerate() {
        setup.add_entry(
            T_CUST,
            TableEntry {
                id: wire::EntryIdW(k as u64 + 1),
                key: *addr as u64,
                prefix_len: *len,
                priority: 0,
                action: TableAction::SetMeta { key: wire::MetaKeyW(M_BASE), value: (k as u64 + 1) * CLASSES as u64 },
            },
        );
    }
    setup.declare_counter_array(C_PKTS, SLOTS);
    setup.declare_counter_array(C_BYTES, SLOTS);
    setup.declare_counter_array(C_NEW, UNNUMBERED_OFFSET);
    setup.declare_register_array(R_SEEN, SEEN_MASK + 1);
    // Stage 1 marks a packet from a host and looks up its source, or
    // an ack's destination (a miss leaves the base at 0); stage 2
    // counts it at base + class, the class being 3 for an ack and
    // tcp + 2 * udp otherwise; stage 3 adds its size there. Stage 4
    // marks a data packet whose address pair is new, and stage 5
    // counts it for its customer and punts it (reason 3). Stage 6
    // punts keepalives (reason 1) and reports (reason 2); the harness
    // forwards everything.
    setup.set_program(
        text::parse_tiny_program(&format!(
            "
            stage alu=9 mem=1
                load    r0, ingress_port
                const   r1, {last_switch_port}
                lt      r2, r1, r0
                const   r3, 1
                xor     r4, r2, r3
                bif     r4 -> 16
                storem  m{edge}, r3
                load    r6, kind
                const   r7, {ack}
                eq      r8, r6, r7
                storem  m{is_ack}, r8
                xor     r9, r8, r3
                load    r5, ip_src
                bif     r9 -> 15
                load    r5, ip_dst
                table   t{t_cust}, r5 -> m{hit}
                noop
            stage alu=16 mem=1
                loadm   r0, m{edge}
                const   r1, 1
                xor     r2, r0, r1
                bif     r2 -> 27
                loadm   r3, m{base}
                loadm   r8, m{is_ack}
                bif     r8 -> 16
                load    r4, ip_proto
                const   r5, 6
                eq      r6, r4, r5
                const   r5, 17
                eq      r7, r4, r5
                add     r3, r3, r6
                add     r3, r3, r7
                add     r3, r3, r7
                bif     r1 -> 18
                const   r9, {class_ack}
                add     r3, r3, r9
                load    r10, seq
                const   r11, 0
                eq      r12, r10, r11
                xor     r13, r12, r1
                bif     r13 -> 25
                const   r14, {unnumbered}
                add     r3, r3, r14
                storem  m{idx}, r3
                counter c{c_pkts}[r3], r1
                noop
            stage alu=3 mem=1
                loadm   r0, m{edge}
                const   r1, 1
                xor     r2, r0, r1
                bif     r2 -> 7
                loadm   r3, m{idx}
                load    r4, size
                counter c{c_bytes}[r3], r4
                noop
            stage alu=9 mem=2
                loadm   r0, m{edge}
                const   r1, 1
                xor     r2, r0, r1
                bif     r2 -> 17
                loadm   r3, m{is_ack}
                bif     r3 -> 17
                load    r4, ip_src
                load    r5, ip_dst
                const   r6, {mix}
                xor     r5, r5, r6
                add     r7, r4, r5
                const   r6, {mask}
                and     r8, r7, r6
                rread   a{seen}[r8] -> r9
                bif     r9 -> 17
                rwrite  a{seen}[r8], r1
                storem  m{new}, r1
                noop
            stage alu=3 mem=1
                loadm   r0, m{new}
                const   r1, 1
                xor     r2, r0, r1
                bif     r2 -> 7
                loadm   r3, m{base}
                counter c{c_new}[r3], r1
                punt    {punt_new}
                noop
            stage alu=12 mem=1
                load    r0, kind
                const   r1, {keepalive}
                eq      r2, r0, r1
                bif     r2 -> 9
                load    r3, ip_proto
                const   r4, {report}
                eq      r2, r3, r4
                bif     r2 -> 11
                bif     r1 -> 12
                punt    1
                bif     r1 -> 12
                punt    2
                noop
            ",
            last_switch_port = APP_PORT - 1,
            edge = M_EDGE,
            hit = M_HIT,
            is_ack = M_ACK,
            ack = KIND_ACK,
            class_ack = CLASS_ACK,
            unnumbered = UNNUMBERED_OFFSET,
            base = M_BASE,
            idx = M_IDX,
            t_cust = T_CUST,
            c_pkts = C_PKTS,
            c_bytes = C_BYTES,
            c_new = C_NEW,
            seen = R_SEEN,
            mask = SEEN_MASK,
            mix = PAIR_MIX,
            new = M_NEW,
            punt_new = PUNT_NEW_PAIR,
            keepalive = KIND_KEEPALIVE,
            report = PROTO_REPORT,
        ))
        .expect("our_logger program"),
    );
    setup
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_assembles_and_fits_a_timer() {
        let customers: Vec<(u32, u8)> = (0..MAX_CUSTOMERS as u32).map(|k| (0x0a00_0000 + (k << 8), 24)).collect();
        let setup = setup(&customers).into_wire();
        assert_eq!(setup.program.stages.len(), 6);
        // A timer carries every counter; at its fullest it must fit in 4096 bytes.
        // No counter passes 4 GB in a 40 s run (a 10 Gbit/s port would take 3 s;
        // ours are 10 Mbit/s), so u32::MAX in every slot is past the worst case.
        let big = u32::MAX as u64;
        let mut full = vec![CounterSnapshot { id: wire::CounterArrayIdW(C_PKTS), values: vec![big; SLOTS as usize] }; 2];
        full.push(CounterSnapshot { id: wire::CounterArrayIdW(C_NEW), values: vec![big; UNNUMBERED_OFFSET as usize] });
        // Leave a quarter of the 4096 for the rest of the event.
        assert!(switch_program_sdk::__export::postcard::to_allocvec(&full).unwrap().len() < 3072);
    }
}
