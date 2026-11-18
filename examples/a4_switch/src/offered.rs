//! Post-policy selected routes and border ports. Every switch receives the
//! same lists; the lowest-numbered switch logs them once, before telemetry.
//! Record 14 keeps its historical name but is NOT the rejected policy offers.
use crate::diary::{stored, varint};
use switch_program_sdk::wire::A4InfoW;

pub const KIND_ROUTES_OFFERED: u8 = 14;
pub const KIND_PORTS: u8 = 15;
pub const KIND_ROUTE_SNAPSHOT: u8 = 22;

fn entry(numbers: impl IntoIterator<Item = u64>) -> Vec<u8> {
    let mut bytes = Vec::new();
    numbers.into_iter().for_each(|n| varint(&mut bytes, n));
    bytes
}

/// An exact byte budget, including the count's growing varint. Never split
/// an entry. An empty record is omitted too if even its header cannot fit.
fn list(kind: u8, lead: &[u8], entries: &[Vec<u8>], budget: usize) -> (Vec<u8>, u64) {
    let base = 1 + lead.len();
    if base + 1 > budget {
        return (vec![], entries.len() as u64);
    }
    let mut bytes = base;
    let mut kept = 0;
    for row in entries {
        if bytes + row.len() + entry([kept + 1]).len() > budget {
            break;
        }
        bytes += row.len();
        kept += 1;
    }
    let mut record = vec![kind];
    record.extend(lead);
    varint(&mut record, kept);
    entries[..kept as usize].iter().for_each(|row| record.extend(row));
    (record, entries.len() as u64 - kept)
}

pub struct Snapshot {
    pub records: Vec<Vec<u8>>,
    pub cut_routes: u64,
    pub cut_ports: u64,
}

impl Snapshot {
    pub fn size(&self) -> usize {
        self.records.iter().map(|r| stored(r)).sum()
    }
}

/// Routes have first claim, then ports. Reserve a status record with totals
/// and written counts even when the lists are too large. The caller gives
/// this reservation to the logging switch before dividing up telemetry.
pub fn snapshot(info: &A4InfoW, budget: usize) -> Snapshot {
    // Four u64 varints plus kind; actual status is usually 5-9 bytes.
    const STATUS_RESERVE: usize = 41;
    assert!(budget >= STATUS_RESERVE);
    let routes: Vec<_> = info
        .routes
        .iter()
        .map(|r| {
            entry(
                [
                    r.addr as u64,
                    r.len as u64,
                    r.switch as u64,
                    r.port as u64,
                    r.rel as u64,
                    r.med as u64,
                    r.as_path.len() as u64,
                ]
                .into_iter()
                .chain(r.as_path.iter().map(|&asn| asn as u64)),
            )
        })
        .collect();
    let (routes, cut_routes) = list(KIND_ROUTES_OFFERED, &[], &routes, budget - STATUS_RESERVE);
    let borders: Vec<_> = info
        .borders
        .iter()
        .map(|b| entry([b.switch as u64, b.port as u64, b.peer_as as u64, b.rel as u64]))
        .collect();
    // Buffer upgrades can give switches different queue sizes. A fixed-width
    // (still ordinary 7-bit) u64 varint makes the shared reservation identical
    // on every switch, regardless of its local queue capacity.
    let mut queue_bytes = entry([info.queue_bytes as u64]);
    while queue_bytes.len() < 10 {
        *queue_bytes.last_mut().unwrap() |= 0x80;
        queue_bytes.push(0);
    }
    let (ports, cut_ports) = list(
        KIND_PORTS,
        &queue_bytes,
        &borders,
        budget - STATUS_RESERVE - stored(&routes),
    );
    let mut status = vec![KIND_ROUTE_SNAPSHOT];
    status.extend(entry([
        info.routes.len() as u64,
        info.routes.len() as u64 - cut_routes,
        info.borders.len() as u64,
        info.borders.len() as u64 - cut_ports,
    ]));
    Snapshot {
        records: [routes, ports, status].into_iter().filter(|r| !r.is_empty()).collect(),
        cut_routes,
        cut_ports,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_never_exceeds_its_budget_even_at_count_varint_boundaries() {
        let rows = vec![vec![255]; 20_000];
        for budget in [0, 1, 2, 3, 128, 129, 130, 131, 16_385, 16_386, 16_387, 30_000] {
            let (record, cut) = list(14, &[], &rows, budget);
            assert!(record.len() <= budget);
            let kept = rows.len() as u64 - cut;
            if !record.is_empty() {
                assert_eq!(record.len(), 1 + entry([kept]).len() + kept as usize);
                if cut > 0 {
                    assert!(1 + entry([kept + 1]).len() + kept as usize + 1 > budget);
                }
            }
        }
    }
}
