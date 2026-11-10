//! Border probe counts and round-trip times per border port
//! (diary record 19, `border_rtt`).
use crate::diary::varint;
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

    /// count, then per port: switch, port, sent, replied, sum_us, max_us.
    pub fn snapshot(&mut self) -> Option<Vec<u8>> {
        if self.ports.is_empty() {
            return None;
        }
        let mut bytes = vec![KIND_BORDER_RTT];
        varint(&mut bytes, self.ports.len() as u64);
        for (&(switch, port), p) in &mut self.ports {
            [
                switch as u64,
                port as u64,
                p.sent,
                p.replied,
                p.sum_ns / 1000,
                std::mem::take(&mut p.max_ns) / 1000,
            ]
            .into_iter()
            .for_each(|n| varint(&mut bytes, n));
        }
        Some(bytes)
    }
}
