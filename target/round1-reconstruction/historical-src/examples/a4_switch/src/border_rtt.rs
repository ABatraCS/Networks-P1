//! Border probe counts and round-trip times per border port
//! (diary record 19, `border_rtt`).
use crate::snapshot::Entry;
use std::collections::BTreeMap;

pub const KIND_BORDER_RTT: u8 = 19;

#[derive(Default)]
struct PortRtt {
    sent: u64,
    replied: u64,
    sum_ns: u64,
    max_ns: u64,
}

/// Keyed by (border switch, border port). The helper that sends a probe
/// counts `sent`; the border switch that gets the reply counts the rest.
/// Counts and the sum are cumulative, the max restarts at each snapshot.
#[derive(Default)]
pub struct BorderRtts {
    ports: BTreeMap<(u32, u16), PortRtt>,
}

impl BorderRtts {
    pub fn probe_sent(&mut self, switch: u32, port: u16) {
        self.ports.entry((switch, port)).or_default().sent += 1;
    }

    pub fn reply(&mut self, switch: u32, port: u16, rtt_ns: u64) {
        let p = self.ports.entry((switch, port)).or_default();
        p.replied += 1;
        p.sum_ns = p.sum_ns.saturating_add(rtt_ns);
        p.max_ns = p.max_ns.max(rtt_ns);
    }

    /// Per port: sent, replied and sum_us, then the max_us since the last call.
    pub fn snapshot(&mut self) -> Vec<Entry> {
        self.ports
            .iter_mut()
            .map(|(&(switch, port), p)| Entry {
                key: vec![switch as u64, port as u64],
                cumulative: vec![p.sent, p.replied, p.sum_ns / 1000],
                extra: vec![std::mem::take(&mut p.max_ns) / 1000],
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(switch: u64, port: u64, cumulative: [u64; 3], max_us: u64) -> Entry {
        Entry { key: vec![switch, port], cumulative: cumulative.to_vec(), extra: vec![max_us] }
    }

    #[test]
    fn there_are_no_entries_before_a_probe() {
        assert_eq!(BorderRtts::default().snapshot(), vec![]);
    }

    #[test]
    fn a_snapshot_has_cumulative_counts_and_the_max_since_the_last_snapshot() {
        let mut rtts = BorderRtts::default();
        rtts.probe_sent(11, 3);
        rtts.probe_sent(11, 3);
        rtts.reply(11, 3, 2_500_000);
        rtts.reply(11, 3, 1_500_000);
        assert_eq!(rtts.snapshot(), vec![entry(11, 3, [2, 2, 4000], 2500)]);
        rtts.probe_sent(11, 3);
        assert_eq!(rtts.snapshot(), vec![entry(11, 3, [3, 2, 4000], 0)]);
    }
}
