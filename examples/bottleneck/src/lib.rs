//! Exact source-IP observations for S6 -> S7. Independent versioned log.
use std::collections::BTreeMap;
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub side: u8,
    pub sec: u32,
    pub drops: u64,
    pub invalid: bool,
    pub counts: BTreeMap<u32, u64>,
    pub activity: BTreeMap<u32, u16>,
}
impl Snapshot {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![
            0xb7,
            2,
            self.side,
            self.invalid as u8,
            self.counts.len() as u8,
        ];
        b.extend(self.sec.to_le_bytes());
        b.extend(self.drops.to_le_bytes());
        for (ip, n) in &self.counts {
            b.extend(ip.to_le_bytes());
            b.extend(n.to_le_bytes());
            b.extend(self.activity.get(ip).copied().unwrap_or(0).to_le_bytes());
        }
        b
    }
    pub fn decode(mut b: &[u8]) -> Option<Vec<Self>> {
        let mut out = Vec::new();
        while !b.is_empty() {
            if b.len() < 17
                || b[..2] != [0xb7, 2]
                || ![6, 7].contains(&b[2])
                || b[3] > 1
                || b[4] > 32
            {
                return None;
            }
            let len = 17 + b[4] as usize * 14;
            if b.len() < len {
                return None;
            }
            let mut counts = BTreeMap::new();
            let mut activity = BTreeMap::new();
            for c in b[17..len].chunks_exact(14) {
                if counts
                    .insert(
                        u32::from_le_bytes(c[..4].try_into().ok()?),
                        u64::from_le_bytes(c[4..12].try_into().ok()?),
                    )
                    .is_some()
                {
                    return None;
                }
                let mask = u16::from_le_bytes(c[12..14].try_into().ok()?);
                if mask > 1023 {
                    return None;
                }
                activity.insert(u32::from_le_bytes(c[..4].try_into().ok()?), mask);
            }
            if counts.values().any(|n| *n > u32::MAX as u64) {
                return None;
            }
            out.push(Self {
                side: b[2],
                invalid: b[3] != 0,
                sec: u32::from_le_bytes(b[5..9].try_into().ok()?),
                drops: u64::from_le_bytes(b[9..17].try_into().ok()?),
                counts,
                activity,
            });
            b = &b[len..];
        }
        Some(out)
    }
}

/// Ten-second windows; one-second guards bound transit time. Thresholds
/// describe a hypothesis, not known grader constants. No sender identity rules.
pub fn detect(log: &[u8]) -> bool {
    let Some(rows) = Snapshot::decode(log) else {
        return false;
    };
    let mut series = BTreeMap::new();
    for row in rows {
        let key = (row.side, row.sec);
        if let Some(old) = series.insert(key, row.clone()) {
            if old != row {
                return false;
            }
        }
    }
    for side in [6, 7] {
        let mut previous: Option<&Snapshot> = None;
        for ((s, _), row) in &series {
            if *s != side || row.invalid {
                continue;
            }
            if let Some(old) = previous {
                if row.drops < old.drops
                    || old
                        .counts
                        .iter()
                        .any(|(ip, n)| row.counts.get(ip).copied().unwrap_or(0) < *n)
                {
                    return false;
                }
            }
            previous = Some(row);
        }
    }
    let delta = |side, a, b, ip| -> Option<u64> {
        let a: &Snapshot = series.get(&(side, a))?;
        let b: &Snapshot = series.get(&(side, b))?;
        b.counts
            .get(&ip)
            .copied()
            .unwrap_or(0)
            .checked_sub(a.counts.get(&ip).copied().unwrap_or(0))
    };
    let mut persistent = BTreeMap::<(u32, u32), u32>::new();
    let end = series.keys().map(|(_, s)| *s).max().unwrap_or(0).min(3600);
    for start in (2..end.saturating_sub(11)).step_by(10) {
        let stop = start + 10;
        if !(start - 1..=stop + 1).all(|s| {
            [6, 7]
                .into_iter()
                .all(|side| series.get(&(side, s)).is_some_and(|r| !r.invalid))
        }) {
            persistent.clear();
            continue;
        }
        let src = &series[&(6, stop + 1)];
        let drop_outer = src.drops.checked_sub(series[&(6, start - 1)].drops);
        let Some(drops) = drop_outer else {
            persistent.clear();
            continue;
        };
        let mut candidates = Vec::new();
        let mut lower_sum = 0;
        let mut upper_sum = 0;
        for &ip in src.counts.keys() {
            let (Some(offered), Some(rx_outer), Some(rx_inner)) = (
                delta(6, start, stop, ip),
                delta(7, start - 1, stop + 1, ip),
                delta(7, start + 1, stop - 1, ip),
            ) else {
                return false;
            };
            let lower_loss = offered.saturating_sub(rx_outer);
            lower_sum += lower_loss;
            upper_sum += offered.saturating_sub(rx_inner);
            if offered >= 200 {
                // With transit <= 1 s, outer arrivals include every delivered
                // packet in the offered cohort; inner arrivals are a subset.
                candidates.push((ip, offered, lower_loss, offered.saturating_sub(rx_inner)));
            }
        }
        let mut hits = BTreeMap::new();
        let inner_drops = series[&(6, stop - 1)]
            .drops
            .checked_sub(series[&(6, start + 1)].drops);
        if drops > 0
            && lower_sum <= drops.saturating_add(8)
            && inner_drops.is_some_and(|d| d <= upper_sum + 100)
        {
            for &(a, na, la, _) in &candidates {
                for &(b, nb, _, ub) in &candidates {
                    let overlap: u32 = (start + 1..=stop)
                        .map(|s| {
                            let m = &series[&(6, s)].activity;
                            (m.get(&a).copied().unwrap_or(0) & m.get(&b).copied().unwrap_or(0))
                                .count_ones()
                        })
                        .sum();
                    if a != b
                        && overlap >= 4
                        && (la as u128) * 100 >= (na as u128) * 30
                        && (la as u128) * 100 * (nb as u128)
                            >= (ub as u128) * 100 * (na as u128) + 20 * (na as u128) * (nb as u128)
                    {
                        let n = persistent.get(&(a, b)).copied().unwrap_or(0) + 1;
                        if n >= 2 {
                            return true;
                        }
                        hits.insert((a, b), n);
                    }
                }
            }
        }
        persistent = hits;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(loss_a: u64, loss_b: u64) -> Vec<Snapshot> {
        (0..40)
            .flat_map(|sec| {
                [6, 7].map(move |side| Snapshot {
                    side,
                    sec,
                    drops: sec as u64 * (loss_a + loss_b),
                    invalid: false,
                    activity: [(0x0a010101, 1023), (0x0a020101, 1023)].into(),
                    counts: [
                        (
                            0x0a010101,
                            sec as u64 * (if side == 6 { 1000 } else { 1000 - loss_a }),
                        ),
                        (
                            0x0a020101,
                            sec as u64 * (if side == 6 { 1000 } else { 1000 - loss_b }),
                        ),
                    ]
                    .into(),
                })
            })
            .collect()
    }
    fn yes(rows: &[Snapshot]) -> bool {
        detect(&rows.iter().flat_map(Snapshot::encode).collect::<Vec<_>>())
    }
    #[test]
    fn unequal_and_identity_invariant() {
        let mut r = fixture(0, 800);
        assert!(yes(&r));
        for row in &mut r {
            row.activity = row
                .activity
                .iter()
                .map(|(ip, n)| (ip ^ 0xffffffff, *n))
                .collect();
            row.counts = row
                .counts
                .iter()
                .map(|(ip, n)| (ip ^ 0xffffffff, *n))
                .collect();
        }
        r.reverse();
        assert!(yes(&r));
    }
    #[test]
    fn similar_smooth_and_solo() {
        for (a, b) in [(0, 0), (500, 500), (800, 800)] {
            assert!(!yes(&fixture(a, b)));
        }
        let mut r = fixture(0, 800);
        for row in &mut r {
            row.counts.remove(&0x0a010101);
        }
        assert!(!yes(&r));
    }
    #[test]
    fn needs_drops_and_complete_reports() {
        for mode in 0..3 {
            let mut r = fixture(0, 800);
            for row in &mut r {
                if mode == 0 {
                    row.drops = 0;
                }
                if mode == 1 {
                    row.invalid = true;
                }
            }
            if mode == 2 {
                r.retain(|x| x.sec % 7 != 0);
            }
            assert!(!yes(&r));
        }
    }
    #[test]
    fn staggered_and_single_window() {
        let mut r = fixture(0, 800);
        for row in &mut r {
            row.activity.insert(0x0a010101, 31);
            row.activity.insert(0x0a020101, 992);
        }
        assert!(!yes(&r));
        assert!(!yes(&fixture(0, 800)
            .into_iter()
            .filter(|r| r.sec < 22)
            .collect::<Vec<_>>()));
    }
    #[test]
    fn excessive_unexplained_drops() {
        let mut r = fixture(0, 800);
        for row in &mut r {
            row.drops *= 100;
        }
        assert!(!yes(&r));
    }
    #[test]
    fn queued_packets_are_not_loss() {
        let mut r = fixture(0, 0);
        for row in &mut r {
            if row.side == 7 {
                row.counts
                    .values_mut()
                    .for_each(|n| *n = n.saturating_sub(1000));
            }
        }
        assert!(!yes(&r));
    }
    #[test]
    fn codec_rejects_truncation_conflict_and_duplicates() {
        let r = fixture(0, 800);
        let mut bytes: Vec<_> = r.iter().flat_map(Snapshot::encode).collect();
        bytes.pop();
        assert!(!detect(&bytes));
        let mut bad = r.clone();
        bad[0].drops += 1;
        bad.extend(r);
        assert!(!yes(&bad));
    }
}
