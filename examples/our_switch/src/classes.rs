//! The queue layout on every port, and which class each customer joins.
//!
//! Five queues, the same on every port, whatever the number of customers:
//! control in q0, then a small and a big class for each sender law. A queue
//! is a service class, not a customer. Fairness between the customers that
//! share a big queue comes from the per-customer policer (`dataplane.rs`
//! stage 6, `fairrate.rs`), so nothing here grows with the contract.
//!
//! A customer is *small* when its ask is met on every port even in the
//! worst case: every customer in the contract crossing this switch's
//! thinnest port. Small customers drain on every visit; their asks fit
//! under the link by construction, so that never takes a big customer's
//! share. Everyone else -- Steam always -- is big. A big customer's green
//! traffic (`fairrate.rs`) joins the small queue of its law as well.

use switch_program_sdk::*;

/// Queue ids. q0 also takes every T_CUST miss (acks) and every injected
/// packet. AIMD and rate-matching senders never share a queue.
pub(crate) const Q_CONTROL: u16 = 0;
pub(crate) const Q_SMALL_AIMD: u16 = 1;
pub(crate) const Q_SMALL_RM: u16 = 2;
pub(crate) const Q_BIG_AIMD: u16 = 3;
pub(crate) const Q_BIG_RM: u16 = 4;
const _: () = assert!(Q_CONTROL == 0 && Q_BIG_RM == 4);

/// Depth of q0..q2, in full-size packets (1000 B). They hold no backlog.
const EVERY_VISIT_CAP: u32 = 4;

/// DRR weight of q0..q2: as large as the wire format allows, so each
/// empties completely on every visit. The quantum is `weight x 1000` bytes
/// with `saturating_mul` (src/egress.rs:156), so this cannot overflow.
const EVERY_VISIT_WEIGHT: u32 = u32::MAX;

/// DRR weight of q3 and q4: equal, so neither law can starve the other.
/// The policer keeps what is admitted near the link rate, so this split
/// only binds while the fair rate overshoots.
const BIG_WEIGHT: u32 = 1;

/// Of the switch's 40-packet pool, what the big queues of every port may
/// hold together. The other 10 stay free for q0..q2.
const BIG_POOL_PACKETS: u32 = 30;
const BIG_CAP_MIN: u32 = 2;
const BIG_CAP_MAX: u32 = 8;

/// The max-min water level of `asks` sharing `capacity_bps`: every ask at
/// or below it is met in full, and everyone else gets exactly it. `None`
/// (Steam) asks without limit. When every ask fits, the level is the whole
/// link.
pub(crate) fn water_level(asks: &[Option<u64>], capacity_bps: u64) -> u64 {
    let mut sorted: Vec<u64> = asks.iter().map(|a| a.unwrap_or(u64::MAX)).collect();
    sorted.sort_unstable();
    let n = sorted.len();
    sorted
        .iter()
        .enumerate()
        .try_fold(capacity_bps, |left, (i, &ask)| {
            let share = left / (n - i) as u64;
            if ask > share { Err(share) } else { Ok(left - ask) }
        })
        .err()
        .unwrap_or(capacity_bps)
}

/// The level at or below which a customer is small at this switch: the
/// whole contract's water level over the thinnest local port. With no
/// capacities known it is 0, and everyone is big.
pub(crate) fn small_level(customers: &[Customer], capacities_bps: &[u64]) -> u64 {
    let asks: Vec<Option<u64>> = customers.iter().map(|c| c.ask_bps).collect();
    capacities_bps.iter().min().map_or(0, |&c| water_level(&asks, c))
}

/// The queue customer `c` joins on every port, given `small_level`.
pub(crate) fn class_queue(c: &Customer, small_level_bps: u64) -> u16 {
    let small = c.ask_bps.is_some_and(|ask| ask <= small_level_bps);
    match (small, c.cca) {
        (true, Cca::Aimd) => Q_SMALL_AIMD,
        // Newer SDKs also describe fixed-rate or undisclosed senders.
        // Keep them out of the AIMD queues, using the same policer as RM.
        (true, Cca::RateMatch | Cca::Fixed | Cca::Withheld) => Q_SMALL_RM,
        (false, Cca::Aimd) => Q_BIG_AIMD,
        (false, Cca::RateMatch | Cca::Fixed | Cca::Withheld) => Q_BIG_RM,
    }
}

/// Depth of q3 and q4: the big queues' share of the pool, split over every
/// local port's two. Past 7 ports the floor of 2 overcommits it slightly.
pub(crate) fn big_queue_cap(n_local_ports: usize) -> u32 {
    (BIG_POOL_PACKETS / (2 * n_local_ports.max(1) as u32)).clamp(BIG_CAP_MIN, BIG_CAP_MAX)
}

/// The queue list every port gets, in queue-id order.
pub(crate) fn queue_specs(n_local_ports: usize) -> Vec<QueueSpec> {
    let every_visit = QueueSpec::new(EVERY_VISIT_CAP).weight(EVERY_VISIT_WEIGHT);
    let big = QueueSpec::new(big_queue_cap(n_local_ports)).weight(BIG_WEIGHT);
    vec![every_visit, every_visit, every_visit, big, big]
}
