//! Local hypothesis: persistent unacknowledged smaller TCP component averaging under 500 B at S3.
#[cfg(feature = "switch")]
mod switch;
#[cfg(feature = "switch")]
switch_program_sdk::switch_program!(switch::Logger);
#[cfg(not(feature = "switch"))]
switch_program_sdk::detect_program!(detect);
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub sec: u16,
    pub port: u8,
    pub n: [u32; 6],
}
impl Row {
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![0x4e, 2, self.port];
        b.extend(self.sec.to_le_bytes());
        for n in self.n {
            b.extend(n.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Option<Vec<Self>> {
        if b.len() % 29 != 0 {
            return None;
        }
        b.chunks_exact(29)
            .map(|c| {
                if c[..2] != [0x4e, 2] || (c[2] >= 32 && c[2] < 254) {
                    return None;
                }
                let sec = u16::from_le_bytes(c[3..5].try_into().ok()?);
                if !(1..=39).contains(&sec) {
                    return None;
                }
                let mut n = [0; 6];
                for (i, v) in c[5..].chunks_exact(4).enumerate() {
                    n[i] = u32::from_le_bytes(v.try_into().ok()?);
                }
                Some(Self { sec, port: c[2], n })
            })
            .collect()
    }
}
pub fn detect(log: &[u8]) -> bool {
    let Some(rows) = Row::decode(log) else {
        return false;
    };
    let mut map = BTreeMap::new();
    for r in rows {
        if r.port == 255 {
            return false;
        }
        if let Some(old) = map.insert((r.port, r.sec), r.clone()) {
            if old != r {
                return false;
            }
        }
    }
    if !(1..=39).all(|s| map.contains_key(&(254, s))) {
        return false;
    }
    (0..32).any(|p| {
        let mut good = 0;
        let mut sums = [0u64; 6];
        // Ignore startup only. Full-duration support rejects late/short side streams.
        for s in 2..=39 {
            let Some(r) = map.get(&(p, s)) else {
                return false;
            };
            let [main, small, _, _, _, main_bytes] = r.n;
            if main >= 100
                && small >= 2
                && small <= main / 10
                && main_bytes as u64 >= 750 * main as u64
            {
                good += 1;
            }
            for k in 0..6 {
                sums[k] += r.n[k] as u64;
            }
        }
        let [main, small, acks, bad, small_bytes, main_bytes] = sums;
        good >= 35
            && bad < 10
            && main_bytes >= 750 * main
            && small >= 76
            && small_bytes > 0
            && small_bytes < 500 * small
            && main + small > acks
            && main.abs_diff(acks) <= 5.max(small / 5)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(size: u32, main_size: u32) -> Vec<Row> {
        (1..=39)
            .flat_map(|sec| {
                [
                    Row {
                        sec,
                        port: 7,
                        n: [408, 6, 408, 0, 6 * size, 408 * main_size],
                    },
                    Row {
                        sec,
                        port: 254,
                        n: [0; 6],
                    },
                ]
            })
            .collect()
    }
    fn yes(r: &[Row]) -> bool {
        detect(&r.iter().flat_map(Row::encode).collect::<Vec<_>>())
    }
    #[test]
    fn accepts_variable_sizes_below_limit() {
        for size in [64, 199, 200, 201, 400, 499] {
            for main in [800, 900, 1000, 1200] {
                assert!(yes(&fixture(size, main)), "{size}/{main}");
            }
        }
    }
    #[test]
    fn average_boundary_is_strict() {
        for size in [500, 501, 600] {
            assert!(!yes(&fixture(size, 1000)));
        }
        let mut r = fixture(400, 1000);
        for row in &mut r {
            if row.port == 7 {
                row.n[4] = 3 * 200 + 3 * 600;
            }
        }
        assert!(yes(&r));
    }
    #[test]
    fn requires_ack_shortfall_but_allows_bin_jitter() {
        let mut r = fixture(200, 1000);
        for row in &mut r {
            if row.port == 7 {
                row.n[2] = 414;
            }
        }
        assert!(!yes(&r));
        for row in &mut r {
            if row.port == 7 {
                row.n[2] = 411;
            }
        }
        assert!(!yes(&r));
        for row in &mut r {
            if row.port == 7 && row.sec >= 2 {
                row.n[2] = if row.sec % 2 == 0 { 400 } else { 416 };
            }
        }
        assert!(yes(&r));
    }
    #[test]
    fn rejects_wrong_destination_and_small_only() {
        let mut r = fixture(200, 1000);
        for row in &mut r {
            if row.port == 7 {
                row.n[3] = 6;
            }
        }
        assert!(!yes(&r));
        assert!(!yes(&fixture(100, 500)));
    }
    #[test]
    fn rejects_missing_conflicting_and_old_format() {
        let mut r = fixture(200, 1000);
        r.retain(|x| x.sec != 20);
        assert!(!yes(&r));
        let mut r = fixture(200, 1000);
        let mut bad = r[0].clone();
        bad.n[0] += 1;
        r.push(bad);
        assert!(!yes(&r));
        let mut b: Vec<_> = fixture(200, 1000).iter().flat_map(Row::encode).collect();
        b[1] = 1;
        assert!(!detect(&b));
        b.pop();
        assert!(!detect(&b));
        assert!(!detect(&[]));
    }
    #[test]
    fn duration_boundary_and_duplicate_order() {
        for gaps in [3, 4] {
            let mut r = fixture(200, 1000);
            for row in &mut r {
                if row.port == 7 && (10..10 + gaps).contains(&row.sec) {
                    row.n[1] = 0;
                    row.n[4] = 0;
                }
            }
            assert_eq!(yes(&r), gaps == 3);
        }
        let mut r = fixture(200, 1000);
        r.extend(r.clone());
        r.reverse();
        assert!(yes(&r));
    }
    #[test]
    fn ack_ownership_invalid_and_huge_values() {
        let mut r = fixture(200, 1000);
        for row in &mut r {
            if row.port == 7 {
                row.n[2] = 0;
            }
        }
        for sec in 1..=39 {
            r.push(Row {
                sec,
                port: 8,
                n: [0, 0, 408, 0, 0, 0],
            });
        }
        assert!(!yes(&r));
        let mut r = fixture(200, 1000);
        r.push(Row {
            sec: 20,
            port: 255,
            n: [0; 6],
        });
        assert!(!yes(&r));
        let mut r = fixture(200, 1000);
        for row in &mut r {
            if row.port == 7 {
                row.n = [u32::MAX; 6];
            }
        }
        assert!(!yes(&r));
    }
    #[test]
    fn destination_allowance_is_global_and_strict() {
        for count in [0, 9, 10] {
            let mut r = fixture(200, 1000);
            for row in &mut r {
                if row.port == 7 && (2..2 + count).contains(&row.sec) {
                    row.n[3] = 1;
                }
            }
            assert_eq!(yes(&r), count < 10);
        }
    }
}
