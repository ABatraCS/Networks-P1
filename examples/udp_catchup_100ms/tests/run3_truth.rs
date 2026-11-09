//! Retrospective truth bounds and explicitly synthetic extensions, not truth replay.
use udp_catchup_100ms::{BINS, UNKNOWN, detect, matches, record};

fn bounds() -> Vec<(u32, u32)> {
    let csv = include_str!("../../../tests/fixtures/fortnite-run3/bins.csv");
    assert_eq!(
        csv.lines().next(),
        Some("switch,port,tick,code,lower,upper,flags")
    );
    let rows: Vec<_> = csv
        .lines()
        .skip(1)
        .enumerate()
        .map(|(tick, row)| {
            let c: Vec<u32> = row.split(',').map(|v| v.parse().unwrap()).collect();
            assert_eq!(c.len(), 7);
            assert_eq!((c[0], c[1], c[2]), (2, 103, tick as u32));
            assert_eq!(c[6], u32::from(tick == 199)); // The last chunk carries FINAL, not missing coverage.
            assert!(c[4] <= c[5]);
            (c[4], c[5])
        })
        .collect();
    assert_eq!(rows.len(), 200);
    rows
}

fn cycle(which: usize, peak: u32) -> Vec<u32> {
    let b = bounds();
    assert!((b[which * 50 + 12].0..=b[which * 50 + 12].1).contains(&peak));
    let mut c: Vec<_> = b[which * 50..(which + 1) * 50]
        .iter()
        .map(|v| v.0)
        .collect();
    c[12] = peak;
    c
}

fn extended(c: &[u32], phase: usize, scale: u32) -> [u32; BINS] {
    std::array::from_fn(|i| c[(i + 50 - phase) % 50] * scale)
}

fn check(n: &[u32; BINS], want: bool) {
    assert_eq!(matches(n), want);
    // Reshuffled identities must not affect interpretation of the same profile.
    for ip in [0x0a2a98c8, 0x0ad34d63] {
        assert_eq!(detect(&record(1, ip, n).unwrap()), want);
    }
}

#[test]
fn measured_coverage_shape_and_conserved_volume() {
    let b = bounds();
    let mut ordinary = [0; 2];
    for c in b.chunks_exact(50) {
        assert!(c[..11].iter().all(|v| *v == (0, 0)));
        assert_eq!(c[11], (9, 9));
        assert_eq!(c[12], (64, 69));
        assert_eq!(c.iter().map(|v| v.0).sum::<u32>(), 281);
        assert_eq!(c.iter().map(|v| v.1).sum::<u32>(), 286);
        for &(lo, hi) in &c[13..] {
            assert_eq!(lo, hi);
            assert!((5..=6).contains(&lo));
            ordinary[(lo - 5) as usize] += 1;
        }
    }
    assert_eq!(ordinary, [56, 92]);
}

#[test]
fn measured_twenty_seconds_hold_only_three_counted_pairs() {
    // Exhaust all 6^4 values allowed by the four compressed peak bins.
    // Unobserved [20,39) stays UNKNOWN, never zero or extrapolated activity.
    // The first hold is in second 0, which is skipped; holds at 5, 10, 15 s remain.
    for assignment in 0..6usize.pow(4) {
        let mut choices = assignment;
        let mut n = [UNKNOWN; BINS];
        for c in 0..4 {
            n[c * 50..(c + 1) * 50].copy_from_slice(&cycle(c, 64 + (choices % 6) as u32));
            choices /= 6;
        }
        check(&n, false);
    }
}

#[test]
fn synthetic_extensions_pass_only_near_a_second_boundary() {
    // Holds starting 3..=7 bins into a second leave >= 3 ordinary bins (> N/5) in the
    // dip second. At 8, only the 9-packet bin lands there and the peak follows.
    let want_by_offset = [true, true, true, false, false, false, false, false, true, true];
    for c in 0..4 {
        for peak in 64..=69 {
            let c = cycle(c, peak);
            for phase in 0..50 {
                for scale in [1, 2, 4] {
                    check(&extended(&c, phase, scale), want_by_offset[phase % 10]);
                }
            }
        }
    }
}

#[test]
fn four_counted_pairs_need_five_cycles_from_zero() {
    let c = cycle(1, 64);
    for count in [4, 5] {
        let mut n = [UNKNOWN; BINS];
        for i in 0..count {
            n[i * 50..(i + 1) * 50].copy_from_slice(&c);
        }
        check(&n, count == 5);
    }
}

#[test]
fn catch_up_must_land_in_the_second_after_the_dip() {
    let c = cycle(1, 64);
    let spread = |from: usize, to: usize| {
        let mut s = c.clone();
        let total: u32 = c[from..to].iter().sum();
        let len = (to - from) as u32;
        for (i, v) in s[from..to].iter_mut().enumerate() {
            *v = total / len + u32::from((i as u32) < total % len);
        }
        assert_eq!(s.iter().sum::<u32>(), c.iter().sum());
        s
    };
    check(&extended(&spread(11, 21), 0, 1), true); // Smeared over about one second.
    check(&extended(&spread(11, 50), 0, 1), false); // Spread over the rest of the cycle.
}

#[test]
fn counterexamples_preserve_the_measured_ordinary_bins() {
    for peak in [64, 69] {
        for (kind, want) in [
            (0, false),
            (1, true),
            (2, false),
            (3, false),
            (4, false),
            (5, true),
            (6, true),
        ] {
            let mut c = cycle(1, peak);
            match kind {
                0 => {
                    c[11] = 6;
                    c[12] = 6;
                } // On/off without catch-up.
                1 => c[12] *= 3,            // Larger burst is still a rebound.
                2 => c[..11].fill(6),       // Burst without silence.
                3 => c[..11].fill(UNKNOWN), // Missing reports are not silence.
                4 => c[12] = UNKNOWN,       // Peak was not observed.
                5 => c[13] = 0,             // Sub-second shape inside the rebound is ignored.
                6 => {
                    c[11] = 6;
                    c[12] = 6;
                    c[18] = peak;
                } // Burst late in the rebound second.
                _ => unreachable!(),
            }
            check(&extended(&c, 0, 1), want);
        }
    }
}

#[test]
fn unknown_seconds_remove_only_their_own_pairs() {
    let c = cycle(1, 69);
    let mut n = [UNKNOWN; BINS];
    for i in 0..6 {
        n[i * 50..(i + 1) * 50].copy_from_slice(&c);
    }
    n[2] = UNKNOWN; // Second 0 is skipped anyway; holds at 5..=25 s give five pairs.
    check(&n, true);
    let cases: [(&[usize], bool); 6] = [
        (&[55], true),  // The dip at 5 s.
        (&[61], true),  // The catch-up at 6 s.
        (&[255], true), // The dip at 25 s.
        (&[55, 105], false),
        (&[61, 111], false),
        (&[55, 255], false),
    ];
    for (bins, want) in cases {
        let mut missing = n;
        for &bin in bins {
            missing[bin] = UNKNOWN;
        }
        check(&missing, want);
    }
}
