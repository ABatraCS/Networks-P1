//! The diary records of the sample aggregator: 16 `delivery` and 17
//! `drop_causes`, cumulative since start-up, written by `snapshot`.
//! Layouts below; current diary reference: a4-notes/log-design.md.
use crate::sample::Samples;
use crate::snapshot::Entry;

pub const KIND_DELIVERY: u8 = 16;
pub const KIND_DROP_CAUSES: u8 = 17;

/// Per (class, dir, port, remote): samples, on_time, late, dropped, 4 bins.
pub fn delivery(samples: &Samples) -> Vec<Entry> {
    samples
        .delivery
        .iter()
        .map(|(&(class, dir, port, remote), d)| Entry {
            key: vec![class as u64, dir as u64, port as u64, remote as u64],
            cumulative: [d.samples, d.on_time, d.late, d.dropped].into_iter().chain(d.bins).collect(),
            extra: vec![],
        })
        .collect()
}

/// Per (class, dropping switch, reason): count.
pub fn drop_causes(samples: &Samples) -> Vec<Entry> {
    samples
        .causes
        .iter()
        .map(|(&(class, switch, reason), &n)| Entry {
            key: vec![class as u64, switch as u64, reason as u64],
            cumulative: vec![n],
            extra: vec![],
        })
        .collect()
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
    fn delivery_is_each_key_with_its_cumulative_counts() {
        assert_eq!(
            delivery(&samples()),
            vec![Entry { key: vec![2, 1, 3, 31], cumulative: vec![5, 3, 1, 1, 1, 2, 1, 0], extra: vec![] }]
        );
    }

    #[test]
    fn drop_causes_is_class_switch_reason_and_count() {
        assert_eq!(drop_causes(&samples()), vec![Entry { key: vec![0, 22, 7], cumulative: vec![2], extra: vec![] }]);
    }

    #[test]
    fn nothing_sampled_has_no_entries() {
        assert_eq!((delivery(&Samples::default()), drop_causes(&Samples::default())), (vec![], vec![]));
    }
}
