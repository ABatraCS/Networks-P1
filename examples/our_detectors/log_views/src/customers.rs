//! Customers: the `CUSTOMERS` ranges, and a profile of how each one sends,
//! to tell which is which once ranges are dealt afresh every run.

use crate::traffic::{self, CLASS_TCP, CLASS_UDP};
use our_logger::Record;

/// The shortest silence `Profile::gaps_3s` counts, in seconds.
const GAP_S: u16 = 3;

/// The ranges, as (prefix, length), in the order `cust - 1` indexes.
/// Empty when the log has no `CUSTOMERS` record.
pub fn ranges(records: &[Record]) -> Vec<(u32, u8)> {
    records.iter().find_map(|r| if let Record::Customers(c) = r { Some(c.clone()) } else { None }).unwrap_or_default()
}

/// The customer whose range holds `addr`, numbered as `TRAFFIC` numbers
/// them (`k + 1` for range `k`).
pub fn owner(ranges: &[(u32, u8)], addr: u32) -> Option<u8> {
    ranges
        .iter()
        .position(|&(prefix, len)| {
            // A /0 shifts by 32, which checked_shl refuses: no bits to match.
            let mask = u32::MAX.checked_shl(32 - u32::from(len.min(32))).unwrap_or(0);
            (addr ^ prefix) & mask == 0
        })
        .map(|k| k as u8 + 1)
}

/// How one customer sent over the run: its data packets by protocol, the
/// seconds it sent data, its gaps of 3 s or more, and its median rate over
/// the seconds it sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub cust: u8,
    pub tcp_pkts: u64,
    pub udp_pkts: u64,
    pub active_secs: usize,
    pub gaps_3s: usize,
    pub median_kbps: u64,
}

/// A profile for every customer that sent data, by customer number.
/// Customer 0, sources in no range, is left out.
pub fn profiles(records: &[Record]) -> Vec<Profile> {
    traffic::per_second(records)
        .into_iter()
        .filter(|&(cust, _)| cust != 0)
        .filter_map(|(cust, series)| {
            let active: Vec<&traffic::Usage> = series.values().filter(|u| u.data_pkts() > 0).collect();
            let mut kbps: Vec<u64> = active.iter().map(|u| u.data_bytes() * 8 / 1000).collect();
            kbps.sort_unstable();
            // None when it only had acks: not a customer that sent.
            let median_kbps = *kbps.get(kbps.len() / 2)?;
            Some(Profile {
                cust,
                tcp_pkts: active.iter().map(|u| u.pkts[CLASS_TCP as usize]).sum(),
                udp_pkts: active.iter().map(|u| u.pkts[CLASS_UDP as usize]).sum(),
                active_secs: active.len(),
                gaps_3s: traffic::gaps(&series).iter().filter(|&&(_, len)| len >= GAP_S).count(),
                median_kbps,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use our_logger::Cell;

    const TCP: u8 = CLASS_TCP;
    const UDP: u8 = CLASS_UDP;
    const A: u32 = 0x0a21_b200; // 10.33.178.0
    const B: u32 = 0x0a06_7e00; // 10.6.126.0

    fn traffic(sec: u16, cust: u8, class: u8, pkts: u16, bytes: u32) -> Record {
        Record::Traffic { switch: 0, sec, cells: vec![Cell { cust, class, pkts, bytes }] }
    }

    #[test]
    fn ranges_are_the_first_customers_record() {
        let records = [Record::Customers(vec![(A, 24), (B, 24)]), Record::Customers(vec![(B, 24)])];
        assert_eq!(ranges(&records), vec![(A, 24), (B, 24)]);
    }

    #[test]
    fn ranges_are_empty_without_a_customers_record() {
        assert_eq!(ranges(&[traffic(0, 1, TCP, 1, 100)]), vec![]);
    }

    #[test]
    fn owner_numbers_customers_from_one_in_log_order() {
        let r = [(A, 24), (B, 24)];
        assert_eq!((owner(&r, A + 7), owner(&r, B + 200)), (Some(1), Some(2)));
    }

    #[test]
    fn owner_is_none_outside_every_range() {
        assert_eq!(owner(&[(A, 24)], A + 256), None);
    }

    #[test]
    fn owner_takes_any_prefix_length_without_trapping() {
        assert_eq!(owner(&[(A, 0)], B), Some(1), "a /0 holds every address");
        assert_eq!(owner(&[(A, 33)], A), Some(1), "past /32 is read as /32");
    }

    #[test]
    fn a_profile_counts_data_packets_by_protocol() {
        let records = [traffic(0, 1, TCP, 10, 10_000), traffic(1, 1, UDP, 3, 300), traffic(1, 1, 3, 9, 360)];
        let p = profiles(&records)[0];
        assert_eq!((p.cust, p.tcp_pkts, p.udp_pkts), (1, 10, 3));
    }

    #[test]
    fn a_profile_counts_active_seconds_and_only_gaps_of_three_or_more() {
        // Data at 0-1, 4, 6, 10: gaps of 2, 1 and 3 seconds.
        let records: Vec<Record> = [0, 1, 4, 6, 10].iter().map(|&s| traffic(s, 1, TCP, 1, 100)).collect();
        let p = profiles(&records)[0];
        assert_eq!((p.active_secs, p.gaps_3s), (5, 1));
    }

    #[test]
    fn a_profile_median_rate_is_over_the_seconds_it_sent() {
        // 1000, 2000 and 9000 bytes a second: 8, 16 and 72 kbit/s.
        let records = [traffic(0, 1, TCP, 1, 1_000), traffic(5, 1, TCP, 1, 9_000), traffic(9, 1, TCP, 1, 2_000)];
        assert_eq!(profiles(&records)[0].median_kbps, 16);
    }

    #[test]
    fn profiles_leave_out_sources_in_no_range() {
        let records = [traffic(0, 0, TCP, 1, 100), traffic(0, 2, UDP, 1, 100)];
        assert_eq!(profiles(&records).iter().map(|p| p.cust).collect::<Vec<_>>(), vec![2]);
    }
}
