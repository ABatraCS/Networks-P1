//! The queue layout every port runs: seven queues, fixed whatever the
//! contract holds. Queue 0 is ours: greetings, LSAs, and anything whose
//! source is not in the contract (acks included), because a T_CUST miss
//! leaves the queue choice alone and an injected packet goes to queue 0.
//! Customers are fitted to six archetypes by law and size, and each
//! archetype has its own queue, so an AIMD sender and a rate-matching one
//! never share:
//!
//! | size | AIMD | rate-matching |
//! |---|---|---|
//! | tiny (ask < 1 Mbit/s) | q1 | q2 |
//! | rated | q3 | q4 |
//! | unlimited | q5 | q6 |
//!
//! The control queue's DRR weight is as large as the wire format allows,
//! so q0 empties completely on every visit however much is waiting. The
//! quantum is computed with `saturating_mul` (src/egress.rs:156), so this
//! cannot overflow. It is not strict priority: q0 still waits one rotation.

use switch_program_sdk::*;

use crate::te::MIN_ASK_BPS;

pub(crate) const Q_CONTROL: u16 = 0;
/// Control plus the six archetypes. The simulator honours up to 16.
pub(crate) const N_QUEUES: usize = 7;
const _: () = assert!(Q_CONTROL == 0 && N_QUEUES <= 16);

/// Control queue depth, in full-size packets (1000 B). Drop-tail only.
pub(crate) const CTRL_QUEUE_CAP: u32 = 4;
const CTRL_QUEUE_WEIGHT: u32 = u32::MAX;

/// D21's per-customer depths: 4 packets, 8 for an unlimited download.
const RATED_CAP: u32 = 4;
const UNLIMITED_CAP: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Size {
    Tiny,
    Rated,
    Unlimited,
}

pub(crate) fn size(c: &Customer) -> Size {
    match c.ask_bps {
        None => Size::Unlimited,
        Some(ask) if ask < MIN_ASK_BPS => Size::Tiny,
        Some(_) => Size::Rated,
    }
}

/// The queue a customer joins: its size picks the row, its law the column.
pub(crate) fn archetype_queue(c: &Customer) -> u16 {
    let row = match size(c) {
        Size::Tiny => 0,
        Size::Rated => 1,
        Size::Unlimited => 2,
    };
    1 + 2 * row + (c.cca == Cca::RateMatch) as u16
}

/// Until part 2: each queue holds its members' D21 depths and weighs its
/// member count; an empty queue gets 1 packet, weight 1.
pub(crate) fn contract_specs(customers: &[Customer]) -> Vec<QueueSpec> {
    let mut specs = vec![QueueSpec::new(CTRL_QUEUE_CAP).weight(CTRL_QUEUE_WEIGHT)];
    specs.extend((1..N_QUEUES as u16).map(|q| {
        let members: Vec<&Customer> = customers.iter().filter(|c| archetype_queue(c) == q).collect();
        let cap: u32 = members.iter().map(|c| if c.ask_bps.is_none() { UNLIMITED_CAP } else { RATED_CAP }).sum();
        QueueSpec::new(cap.max(1)).weight((members.len() as u32).max(1))
    }));
    specs
}
