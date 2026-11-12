//! Hello timestamps and the one-way delay they measure per internal port
//! (diary record 18, `link_delay`).
use crate::snapshot::Entry;
use std::collections::BTreeMap;

pub const KIND_LINK_DELAY: u8 = 18;

/// The sender's id, then its clock when it sent the hello.
pub fn hello_payload(me: u32, now_ns: u64) -> Vec<u8> {
    [me.to_le_bytes().as_slice(), now_ns.to_le_bytes().as_slice()].concat()
}

/// The send time of a hello from `neighbour`; None for any other payload.
pub fn sent_ns(payload: &[u8], neighbour: u32) -> Option<u64> {
    let (id, sent) = payload.split_first_chunk::<4>()?;
    (id == &neighbour.to_le_bytes()).then_some(())?;
    Some(u64::from_le_bytes(sent.try_into().ok()?))
}

#[derive(Default)]
struct PortDelay {
    hellos: u64,
    sum_ns: u64,
    max_ns: u64,
}

/// Hellos received per internal port; hellos and the sum are cumulative,
/// the max restarts at each snapshot.
#[derive(Default)]
pub struct LinkDelays {
    ports: BTreeMap<u16, PortDelay>,
}

impl LinkDelays {
    pub fn add(&mut self, port: u16, delay_ns: u64) {
        let p = self.ports.entry(port).or_default();
        p.hellos += 1;
        p.sum_ns = p.sum_ns.saturating_add(delay_ns);
        p.max_ns = p.max_ns.max(delay_ns);
    }

    /// Per port: hellos and sum_us, then the max_us since the last call.
    pub fn snapshot(&mut self) -> Vec<Entry> {
        self.ports
            .iter_mut()
            .map(|(&port, p)| Entry {
                key: vec![port as u64],
                cumulative: vec![p.hellos, p.sum_ns / 1000],
                extra: vec![std::mem::take(&mut p.max_ns) / 1000],
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hello_payload_is_the_sender_id_then_its_send_time() {
        let payload = hello_payload(13, 0x0102_0304_0506);
        assert_eq!(payload.len(), 12);
        assert_eq!(payload[..4], 13u32.to_le_bytes());
        assert_eq!(payload[4..], 0x0102_0304_0506u64.to_le_bytes());
    }

    #[test]
    fn the_send_time_is_read_only_from_a_payload_of_exactly_the_neighbours_hello() {
        let good = hello_payload(13, 777);
        assert_eq!(sent_ns(&good, 13), Some(777));
        assert_eq!(sent_ns(&good, 14), None, "another sender");
        assert_eq!(sent_ns(&13u32.to_le_bytes(), 13), None, "the old id-only hello");
        assert_eq!(sent_ns(&[good.clone(), vec![0]].concat(), 13), None, "trailing bytes");
        assert_eq!(sent_ns(&[], 13), None);
    }

    fn entry(port: u64, hellos: u64, sum_us: u64, max_us: u64) -> Entry {
        Entry { key: vec![port], cumulative: vec![hellos, sum_us], extra: vec![max_us] }
    }

    #[test]
    fn there_are_no_entries_before_a_hello_arrives() {
        assert_eq!(LinkDelays::default().snapshot(), vec![]);
    }

    #[test]
    fn a_snapshot_has_cumulative_hellos_and_microseconds_and_the_max_since_the_last_snapshot() {
        let mut delays = LinkDelays::default();
        delays.add(2, 3_400_000);
        delays.add(2, 1_100_000);
        delays.add(1, 500_000);
        assert_eq!(delays.snapshot(), vec![entry(1, 1, 500, 500), entry(2, 2, 4500, 3400)]);
        delays.add(2, 2_000_000);
        assert_eq!(
            delays.snapshot(),
            vec![entry(1, 1, 500, 0), entry(2, 3, 6500, 2000)],
            "port 1 saw no hello since: its max restarts at 0"
        );
    }

    #[test]
    fn delay_is_rounded_down_to_whole_microseconds() {
        let mut delays = LinkDelays::default();
        delays.add(1, 1_999);
        assert_eq!(delays.snapshot(), vec![entry(1, 1, 1, 1)]);
    }
}
