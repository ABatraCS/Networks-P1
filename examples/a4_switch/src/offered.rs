//! The routes our neighbours offer this AS and our border ports, as the
//! diary's records 14 and 15. Every switch is told the same lists, so only
//! one writes them.
use crate::diary::{stored, varint};
use switch_program_sdk::wire::A4InfoW;

pub const KIND_ROUTES_OFFERED: u8 = 14;
pub const KIND_PORTS: u8 = 15;

/// Bytes a count varint can take: it never needs more for a list this size.
const COUNT_ROOM: usize = 3;

/// A record of `kind`, the `lead` bytes, the entry count, then as many
/// leading entries as fit in `budget` stored bytes; with how many were cut.
fn list(kind: u8, lead: &[u8], entries: &[Vec<u8>], budget: usize) -> (Vec<u8>, u64) {
    let mut room = budget.saturating_sub(stored(&[kind]) + stored(lead) + COUNT_ROOM);
    let kept = entries
        .iter()
        .take_while(|entry| match room.checked_sub(stored(entry)) {
            Some(rest) => {
                room = rest;
                true
            }
            None => false,
        })
        .count();
    let mut record = vec![kind];
    record.extend(lead);
    varint(&mut record, kept as u64);
    entries[..kept].iter().for_each(|entry| record.extend(entry));
    (record, (entries.len() - kept) as u64)
}

fn entry(numbers: impl IntoIterator<Item = u64>) -> Vec<u8> {
    let mut bytes = Vec::new();
    numbers.into_iter().for_each(|n| varint(&mut bytes, n));
    bytes
}

/// Both records, each with the number of entries cut, ports first because
/// they are few. They share `budget` stored bytes.
pub fn records(info: &A4InfoW, budget: usize) -> [(Vec<u8>, u64); 2] {
    let borders: Vec<_> = info
        .borders
        .iter()
        .map(|b| entry([b.switch as u64, b.port as u64, b.peer_as as u64, b.rel as u64]))
        .collect();
    let (ports, cut_ports) = list(KIND_PORTS, &entry([info.queue_bytes as u64]), &borders, budget);
    let routes: Vec<_> = info
        .routes
        .iter()
        .map(|r| {
            entry(
                [r.addr as u64, r.len as u64, r.switch as u64, r.port as u64, r.rel as u64, r.med as u64, r.as_path.len() as u64]
                    .into_iter()
                    .chain(r.as_path.iter().map(|&asn| asn as u64)),
            )
        })
        .collect();
    let left = budget.saturating_sub(stored(&ports));
    [(ports, cut_ports), list(KIND_ROUTES_OFFERED, &[], &routes, left)]
}
