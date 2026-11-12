//! A2's fixed five DRR classes, adapted to A4's DSCP and byte budgets.
//! Control, Trading and Calls drain each visit; Web and Video share the
//! remaining service equally. No A2 rate-contract policer: A4 has no asks.
use switch_program_sdk::*;

pub fn class_queue(class: u8) -> u16 {
    match class {
        wire::A4_TRADING => 1,
        wire::A4_CALLS => 2,
        wire::A4_VIDEO => 4,
        _ => 3,
    }
}

pub fn specs(queue_bytes: u64) -> Vec<QueueSpec> {
    // Reserve at least one packet for each priority queue and divide the
    // remaining budget among bulk queues. Sum stays within the per-port
    // budget for normal A4 hardware (12,500 B or more), protecting control
    // from a pool exhausted by bulk traffic on other ports.
    let packets = (queue_bytes / 1000).min(u32::MAX as u64) as u32;
    let urgent = (packets / 6).clamp(1, 4);
    let bulk = packets.saturating_sub(1 + 2 * urgent) / 2;
    vec![
        QueueSpec::new(1).weight(u32::MAX),
        QueueSpec::new(urgent).weight(u32::MAX),
        QueueSpec::new(urgent).weight(u32::MAX),
        QueueSpec::new(bulk.max(1)).weight(1),
        QueueSpec::new(bulk.max(1)).weight(1),
    ]
}
