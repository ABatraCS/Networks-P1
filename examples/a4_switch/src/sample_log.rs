//! The diary records of the sample aggregator: 16 `delivery` and 17
//! `drop_causes`, cumulative since start-up. Layouts: a4-notes/log-v3-spec.md.
use crate::diary::varint;
use crate::sample::Samples;

pub const KIND_DELIVERY: u8 = 16;
pub const KIND_DROP_CAUSES: u8 = 17;

fn record(kind: u8, entries: Vec<Vec<u64>>) -> Option<Vec<u8>> {
    if entries.is_empty() {
        return None;
    }
    let mut bytes = vec![kind];
    varint(&mut bytes, entries.len() as u64);
    entries.iter().flatten().for_each(|&n| varint(&mut bytes, n));
    Some(bytes)
}

/// count, then per (class, dir, port, remote): samples, on_time, late,
/// dropped, 4 bins. None if nothing was sampled.
pub fn delivery(samples: &Samples) -> Option<Vec<u8>> {
    let entries = samples
        .delivery
        .iter()
        .map(|(&(class, dir, port, remote), d)| {
            [class as u64, dir as u64, port as u64, remote as u64, d.samples, d.on_time, d.late, d.dropped]
                .into_iter()
                .chain(d.bins)
                .collect()
        })
        .collect();
    record(KIND_DELIVERY, entries)
}

/// count, then per (class, dropping switch, reason): count.
pub fn drop_causes(samples: &Samples) -> Option<Vec<u8>> {
    let entries = samples
        .causes
        .iter()
        .map(|(&(class, switch, reason), &n)| vec![class as u64, switch as u64, reason as u64, n])
        .collect();
    record(KIND_DROP_CAUSES, entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{Delivery, DIR_IN};

    fn samples() -> Samples {
        let mut samples = Samples::default();
        samples.delivery.insert(
            (2, DIR_IN, 3, 31),
            Delivery { samples: 5, on_time: 3, late: 1, dropped: 1, bins: [1, 2, 1, 0] },
        );
        samples.causes.insert((0, 22, 7), 2);
        samples
    }

    #[test]
    fn delivery_is_a_count_then_each_key_and_its_counts_as_varints() {
        assert_eq!(delivery(&samples()), Some(vec![16, 1, 2, 1, 3, 31, 5, 3, 1, 1, 1, 2, 1, 0]));
    }

    #[test]
    fn drop_causes_is_a_count_then_class_switch_reason_and_count() {
        assert_eq!(drop_causes(&samples()), Some(vec![17, 1, 0, 22, 7, 2]));
    }

    #[test]
    fn nothing_sampled_writes_no_record() {
        assert_eq!((delivery(&Samples::default()), drop_causes(&Samples::default())), (None, None));
    }
}
