//! What the controller makes of what it hears, as records.
//!
//! **Traffic.** At each second boundary, the counters' change since the
//! last one, and the new pairs punted since.
//!
//! **Latency, per port, per second.** Every keepalive punted to the controller
//! gives `arrived_ns - sent_ns`, the link's one-way delay toward us. Each
//! window the switch reports how many it heard on each port, and the 1st,
//! 50th and 99th percentile of their delay. A saturated link loses
//! keepalives, so the count says how much of the window the percentiles
//! saw.
//!
//! **Silence.** As in `broken_link`: a port quiet for `QUIET` keepalive
//! periods makes a `SILENT` record, and one that speaks again a `HEARD`.

use switch_program_sdk::*;

use super::OurLogger;
use super::dataplane::{C_BYTES, C_NEW, C_PKTS, SLOTS, UNNUMBERED_OFFSET};
use crate::log::record::{CLASSES, CLASS_NEW, Cell, PortLatency, Record, UNNUMBERED_BIT};

/// A port is silent after this many keepalive periods without one.
const QUIET: u64 = 10;
const SECOND_NS: u64 = 1_000_000_000;
pub(super) const WINDOW_NS: u64 = SECOND_NS;
/// The handout's run length. No timer fires at its end, so the last
/// latency window closes a second early, with time to reach the log.
const RUN_NS: u64 = 40 * SECOND_NS;
const LAST_WINDOW_NS: u64 = RUN_NS - SECOND_NS;
/// Traffic cells per report, so a report stays well inside a packet.
const MAX_CELLS: usize = 100;
/// Pairs per PAIRS record, so a report stays well inside a packet.
const MAX_PAIRS: usize = 100;

/// The `q`-th percentile of `sorted`, nearest rank.
fn percentile(sorted: &[u32], q: u64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (q * sorted.len() as u64).div_ceil(100).max(1) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

impl OurLogger {
    /// A port quiet for QUIET periods, or speaking again, is a record.
    pub(super) fn watch_links(&mut self, now_ns: u64, out: &mut Vec<Action>) {
        let quiet = QUIET * self.period_ns;
        let mut ports: Vec<u16> = self.heard.keys().copied().collect();
        ports.sort_unstable();
        for port in ports {
            let (neighbour, last) = self.heard[&port];
            let is_quiet = now_ns.saturating_sub(last) >= quiet;
            if is_quiet == self.silent.contains(&port) {
                continue;
            }
            if is_quiet {
                self.silent.insert(port);
            } else {
                self.silent.remove(&port);
            }
            let at = if is_quiet { last } else { now_ns };
            let r = Record::Link { silent: is_quiet, switch: self.me as u8, neighbour: neighbour as u8, port, at_ms: (at / 1_000_000) as u32 };
            self.report.originate(r, out);
        }
    }

    /// At each second boundary, what entered here since the last one.
    pub(super) fn count_traffic(&mut self, now_ns: u64, counters: &[CounterSnapshot], out: &mut Vec<Action>) {
        let sec = now_ns / SECOND_NS;
        if sec == self.last_sec {
            return;
        }
        let (Some(pkts), Some(bytes), Some(new)) = (
            counters.iter().find(|c| c.id.0 == C_PKTS),
            counters.iter().find(|c| c.id.0 == C_BYTES),
            counters.iter().find(|c| c.id.0 == C_NEW),
        ) else {
            return;
        };
        let mut cells = Vec::new();
        for i in 0..(SLOTS as usize).min(pkts.values.len()).min(bytes.values.len()) {
            let dp = pkts.values[i] - self.last_pkts[i];
            if dp == 0 {
                continue;
            }
            let db = bytes.values[i] - self.last_bytes[i];
            let (j, flag) = if i as u32 >= UNNUMBERED_OFFSET { (i as u32 - UNNUMBERED_OFFSET, UNNUMBERED_BIT) } else { (i as u32, 0) };
            cells.push(Cell { cust: (j / CLASSES) as u8, class: (j % CLASSES) as u8 | flag, pkts: dp.min(u16::MAX as u64) as u16, bytes: db.min(u32::MAX as u64) as u32 });
            self.last_pkts[i] = pkts.values[i];
            self.last_bytes[i] = bytes.values[i];
        }
        for i in 0..self.last_new.len().min(new.values.len()) {
            let dn = new.values[i] - self.last_new[i];
            if dn > 0 {
                cells.push(Cell { cust: (i as u32 / CLASSES) as u8, class: CLASS_NEW, pkts: dn.min(u16::MAX as u64) as u16, bytes: 0 });
                self.last_new[i] = new.values[i];
            }
        }
        // Labelled with the second that just ended.
        let ended = self.last_sec as u16;
        self.last_sec = sec;
        for chunk in cells.chunks(MAX_CELLS) {
            self.report.originate(Record::Traffic { switch: self.me as u8, sec: ended, cells: chunk.to_vec() }, out);
        }
        let pairs = std::mem::take(&mut self.new_pairs);
        for chunk in pairs.chunks(MAX_PAIRS) {
            self.report.originate(Record::Pairs { switch: self.me as u8, sec: ended, pairs: chunk.to_vec() }, out);
        }
    }

    /// At the end of each window, every port's keepalive delays.
    pub(super) fn report_latency(&mut self, now_ns: u64, out: &mut Vec<Action>) {
        let end = self.window_end_ns;
        if now_ns < end {
            return;
        }
        // Every WINDOW_NS up to 39 s, which closes the last one; then never.
        self.window_end_ns = if end + WINDOW_NS < RUN_NS {
            end + WINDOW_NS
        } else if end < LAST_WINDOW_NS {
            LAST_WINDOW_NS
        } else {
            u64::MAX
        };
        let end_s = (end / SECOND_NS) as u16;
        let mut ports: Vec<u16> = self.heard.keys().copied().collect();
        ports.sort_unstable();
        let rows = ports
            .into_iter()
            .map(|port| {
                let mut d = self.delays.remove(&port).unwrap_or_default();
                d.sort_unstable();
                PortLatency {
                    port,
                    neighbour: self.heard[&port].0 as u8,
                    count: d.len().min(u16::MAX as usize) as u16,
                    p1: percentile(&d, 1),
                    p50: percentile(&d, 50),
                    p99: percentile(&d, 99),
                }
            })
            .collect::<Vec<_>>();
        self.delays.clear();
        if !rows.is_empty() {
            self.report.originate(Record::Latency { switch: self.me as u8, end_s, ports: rows }, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_nearest_rank() {
        let d: Vec<u32> = (1..=100).collect();
        assert_eq!((percentile(&d, 1), percentile(&d, 50), percentile(&d, 99)), (1, 50, 99));
        assert_eq!(percentile(&[7], 99), 7);
        assert_eq!(percentile(&[], 50), 0);
    }
}
