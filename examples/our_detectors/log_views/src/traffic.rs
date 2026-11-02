//! Traffic entering the network: the `TRAFFIC` record's classes 0-3, per
//! customer, per second, summed over the switches it entered at.

use our_logger::{CLASS_ACK, CLASSES, Cell, Record, UNNUMBERED_BIT};
use std::collections::{BTreeMap, BTreeSet};

/// Class numbers, as `our_logger::CLASS_NAMES` orders them.
pub const CLASS_TCP: u8 = 1;
pub const CLASS_UDP: u8 = 2;

/// One customer's packets and bytes in one second, by class (other, TCP,
/// UDP, ack). Packets with no sequence number are in their class too, and
/// counted again in `unnumbered_pkts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub pkts: [u64; CLASSES as usize],
    pub bytes: [u64; CLASSES as usize],
    pub unnumbered_pkts: u64,
}

impl Usage {
    /// Packets that are not acks.
    pub fn data_pkts(&self) -> u64 {
        self.pkts[..CLASS_ACK as usize].iter().sum()
    }

    /// Bytes that are not acks.
    pub fn data_bytes(&self) -> u64 {
        self.bytes[..CLASS_ACK as usize].iter().sum()
    }
}

/// Every traffic cell as (switch, second, class, cell).
fn cells(records: &[Record]) -> impl Iterator<Item = (u8, u16, usize, &Cell)> {
    records
        .iter()
        .filter_map(|r| match r {
            Record::Traffic { switch, sec, cells } => Some(cells.iter().map(move |c| (*switch, *sec, c))),
            _ => None,
        })
        .flatten()
        .filter_map(|(switch, sec, c)| {
            let class = c.class & !UNNUMBERED_BIT;
            // Class 4 counts new connections, not packets; past it is not ours.
            ((class as u32) < CLASSES).then_some((switch, sec, class as usize, c))
        })
}

/// customer -> second -> what it sent. Seconds it sent nothing are absent.
pub fn per_second(records: &[Record]) -> BTreeMap<u8, BTreeMap<u16, Usage>> {
    cells(records).fold(BTreeMap::new(), |mut by_cust: BTreeMap<u8, BTreeMap<u16, Usage>>, (_, sec, class, c)| {
        let usage = by_cust.entry(c.cust).or_default().entry(sec).or_default();
        usage.pkts[class] += c.pkts as u64;
        usage.bytes[class] += c.bytes as u64;
        if c.class & UNNUMBERED_BIT != 0 {
            usage.unnumbered_pkts += c.pkts as u64;
        }
        by_cust
    })
}

/// A second under 1/QUIET_SHARE of the median second's data bytes is
/// silent: a scanner's probes in an off phase are not the customer sending.
const QUIET_SHARE: u64 = 4;

/// Every stretch of silent seconds, strictly between the first and last
/// second that sent, as (first silent second, length).
pub fn gaps(series: &BTreeMap<u16, Usage>) -> Vec<(u16, u16)> {
    let mut rates: Vec<u64> = series.values().filter(|u| u.data_pkts() > 0).map(Usage::data_bytes).collect();
    rates.sort_unstable();
    let Some(&median) = rates.get(rates.len() / 2) else { return Vec::new() };
    let sent: Vec<u16> = series
        .iter()
        .filter(|(_, u)| u.data_pkts() > 0 && u.data_bytes() * QUIET_SHARE >= median)
        .map(|(&s, _)| s)
        .collect();
    sent.windows(2).filter(|w| w[1] - w[0] > 1).map(|w| (w[0] + 1, w[1] - w[0] - 1)).collect()
}

/// The longest of `gaps`, the first of them on a tie.
pub fn longest_gap(series: &BTreeMap<u16, Usage>) -> Option<(u16, u16)> {
    // max_by_key keeps the last of equals, so look from the end.
    gaps(series).into_iter().rev().max_by_key(|&(_, len)| len)
}

/// switch -> the seconds its `TRAFFIC` reached the log. Every switch sends
/// one each second, empty or not, so a second missing here was lost on the
/// way, and its customers' silence then is not evidence.
pub fn reported(records: &[Record]) -> BTreeMap<u8, BTreeSet<u16>> {
    records.iter().fold(BTreeMap::new(), |mut by_switch: BTreeMap<u8, BTreeSet<u16>>, r| {
        if let Record::Traffic { switch, sec, .. } = r {
            by_switch.entry(*switch).or_default().insert(*sec);
        }
        by_switch
    })
}

/// customer -> the switches its data entered the network at.
pub fn entry_switches(records: &[Record]) -> BTreeMap<u8, BTreeSet<u8>> {
    cells(records).filter(|&(_, _, class, _)| class != CLASS_ACK as usize).fold(
        BTreeMap::new(),
        |mut at: BTreeMap<u8, BTreeSet<u8>>, (switch, _, _, c)| {
            at.entry(c.cust).or_default().insert(switch);
            at
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::CLASS_NEW;

    const TCP: u8 = CLASS_TCP;
    const UDP: u8 = CLASS_UDP;

    fn cell(cust: u8, class: u8, pkts: u16, bytes: u32) -> Cell {
        Cell { cust, class, pkts, bytes }
    }

    fn traffic(switch: u8, sec: u16, cells: Vec<Cell>) -> Record {
        Record::Traffic { switch, sec, cells }
    }

    /// One TCP packet in each of `secs`.
    fn series(secs: &[u16]) -> BTreeMap<u16, Usage> {
        secs.iter().map(|&s| (s, Usage { pkts: [0, 1, 0, 0], bytes: [0, 1000, 0, 0], unnumbered_pkts: 0 })).collect()
    }

    /// TCP seconds from second 0, carrying these bytes each.
    fn rates(bytes: &[u64]) -> BTreeMap<u16, Usage> {
        bytes.iter().zip(0..).map(|(&b, s)| (s, Usage { pkts: [0, 1, 0, 0], bytes: [0, b, 0, 0], unnumbered_pkts: 0 })).collect()
    }

    #[test]
    fn per_second_sums_a_customers_cells_across_switches() {
        let records = [traffic(0, 5, vec![cell(1, TCP, 10, 10_000)]), traffic(3, 5, vec![cell(1, TCP, 2, 2_000)])];
        let usage = per_second(&records)[&1][&5];
        assert_eq!((usage.pkts[TCP as usize], usage.bytes[TCP as usize]), (12, 12_000));
    }

    #[test]
    fn per_second_counts_unnumbered_packets_in_their_class_and_apart() {
        let records = [traffic(0, 5, vec![cell(1, UDP, 7, 700), cell(1, UDP | UNNUMBERED_BIT, 3, 300)])];
        let usage = per_second(&records)[&1][&5];
        assert_eq!((usage.pkts[UDP as usize], usage.unnumbered_pkts), (10, 3));
    }

    #[test]
    fn per_second_leaves_out_new_connection_cells() {
        let records = [traffic(0, 5, vec![cell(1, CLASS_NEW, 4, 0)])];
        assert_eq!(per_second(&records).get(&1), None);
    }

    #[test]
    fn per_second_skips_a_class_out_of_range_instead_of_trapping() {
        let records = [traffic(0, 5, vec![cell(1, 9, 4, 400)])];
        assert_eq!(per_second(&records).get(&1), None);
    }

    #[test]
    fn data_leaves_out_acks() {
        let usage = Usage { pkts: [1, 2, 3, 40], bytes: [10, 20, 30, 400], unnumbered_pkts: 0 };
        assert_eq!((usage.data_pkts(), usage.data_bytes()), (6, 60));
    }

    #[test]
    fn gaps_are_the_silent_stretches_strictly_inside_the_data() {
        assert_eq!(gaps(&series(&[3, 4, 7, 8, 10])), vec![(5, 2), (9, 1)]);
    }

    #[test]
    fn a_second_with_only_acks_is_silent() {
        let mut s = series(&[1, 3]);
        s.insert(2, Usage { pkts: [0, 0, 0, 5], bytes: [0, 0, 0, 200], unnumbered_pkts: 0 });
        assert_eq!(gaps(&s), vec![(2, 1)]);
    }

    #[test]
    fn a_trickle_far_below_the_median_is_silent() {
        // A scanner's probes landing in a customer's off phase.
        assert_eq!(gaps(&rates(&[900, 900, 900, 5, 5, 900, 900])), vec![(3, 2)]);
    }

    #[test]
    fn a_second_sends_from_a_quarter_of_the_median_up() {
        assert_eq!(gaps(&rates(&[800, 800, 199, 800, 800])), vec![(2, 1)]);
        assert_eq!(gaps(&rates(&[800, 800, 200, 800, 800])), vec![]);
    }

    #[test]
    fn longest_gap_is_none_without_a_gap() {
        assert_eq!(longest_gap(&series(&[0, 1, 2])), None);
        assert_eq!(longest_gap(&BTreeMap::new()), None);
    }

    #[test]
    fn longest_gap_picks_the_longest_and_the_first_on_a_tie() {
        assert_eq!(longest_gap(&series(&[0, 3, 4, 20, 23])), Some((5, 15)));
        assert_eq!(longest_gap(&series(&[0, 3, 6])), Some((1, 2)));
    }

    #[test]
    fn reported_names_every_second_a_switch_sent_even_an_empty_one() {
        let records = [traffic(0, 1, vec![cell(1, TCP, 5, 5_000)]), traffic(0, 3, vec![]), traffic(4, 1, vec![])];
        assert_eq!(reported(&records), BTreeMap::from([(0, BTreeSet::from([1, 3])), (4, BTreeSet::from([1]))]));
    }

    #[test]
    fn entry_switches_are_where_data_enters_not_where_acks_come_back() {
        let records = [traffic(0, 1, vec![cell(1, TCP, 5, 5_000)]), traffic(5, 1, vec![cell(1, CLASS_ACK, 5, 200)])];
        assert_eq!(entry_switches(&records)[&1], BTreeSet::from([0]));
    }
}
