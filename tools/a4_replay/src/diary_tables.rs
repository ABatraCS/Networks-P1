//! Per-kind CSV tables for the cumulative records. Each row is one record;
//! `d_` columns give the change since that switch's previous row.
use crate::diary::{Entry, Record, kind_label};
use std::collections::BTreeMap;

fn by_time_then_switch(entries: &[Entry]) -> Vec<&Entry> {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by_key(|e| (e.t_ms, e.switch));
    sorted
}

pub fn selfcheck_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<u32, (u64, u64)> = BTreeMap::new();
    let mut csv = "t_ms,switch,counters_seen,first_trace_ms,rejected_replies,d_rejected_replies,inject_refusals,d_inject_refusals\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::SelfCheck { counters_seen, first_trace_ms, rejected_replies, inject_refusals } = e.record else {
            continue;
        };
        let (was_rejected, was_refused) = previous.insert(e.switch, (rejected_replies, inject_refusals)).unwrap_or((0, 0));
        csv.push_str(&format!(
            "{},{},{},{first_trace_ms},{rejected_replies},{},{inject_refusals},{}\n",
            e.t_ms,
            e.switch,
            counters_seen as u8,
            rejected_replies.saturating_sub(was_rejected),
            inject_refusals.saturating_sub(was_refused)
        ));
    }
    csv
}

/// A kind absent from a coverage record has omitted none, so a kind that
/// disappears from a later record is a restart and its delta is its count.
pub fn coverage_csv(entries: &[Entry]) -> String {
    let mut previous: BTreeMap<(u32, u8), u64> = BTreeMap::new();
    let mut csv = "t_ms,switch,kind,omitted,d_omitted\n".to_string();
    for e in by_time_then_switch(entries) {
        let Record::Coverage(omitted) = &e.record else { continue };
        for &(kind, count) in omitted {
            let was = previous.insert((e.switch, kind), count).unwrap_or(0);
            csv.push_str(&format!("{},{},{},{count},{}\n", e.t_ms, e.switch, kind_label(kind), count.saturating_sub(was)));
        }
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t_ms: u32, switch: u32, record: Record) -> Entry {
        Entry { switch, t_ms, record }
    }

    fn selfcheck(first_trace_ms: u64, rejected_replies: u64, inject_refusals: u64) -> Record {
        Record::SelfCheck { counters_seen: false, first_trace_ms, rejected_replies, inject_refusals }
    }

    #[test]
    fn selfcheck_rows_give_each_snapshot_and_its_change_per_switch() {
        let entries = vec![
            at(10_000, 11, selfcheck(102, 5, 70)),
            at(5_000, 11, selfcheck(0, 2, 70)),
            at(5_000, 12, selfcheck(0, 1, 0)),
        ];
        assert_eq!(
            selfcheck_csv(&entries),
            "t_ms,switch,counters_seen,first_trace_ms,rejected_replies,d_rejected_replies,inject_refusals,d_inject_refusals\n\
             5000,11,0,0,2,2,70,70\n\
             5000,12,0,0,1,1,0,0\n\
             10000,11,0,102,5,3,70,0\n"
        );
    }

    #[test]
    fn coverage_rows_name_each_omitted_kind_with_its_change() {
        let entries = vec![
            at(5_000, 11, Record::Coverage(vec![(5, 3), (14, 1)])),
            at(10_000, 11, Record::Coverage(vec![(5, 4), (6, 2), (14, 1)])),
            at(10_000, 12, Record::Coverage(vec![])),
        ];
        assert_eq!(
            coverage_csv(&entries),
            "t_ms,switch,kind,omitted,d_omitted\n\
             5000,11,drops,3,3\n\
             5000,11,14,1,1\n\
             10000,11,drops,4,1\n\
             10000,11,inject,2,2\n\
             10000,11,14,1,0\n"
        );
    }
}
