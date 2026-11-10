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
fn measured_twenty_seconds_are_insufficient_for_every_peak_assignment() {
    // Exhaust all 6^4 values allowed by the four compressed peak bins.
    // Unobserved [20,39) stays UNKNOWN, never zero or extrapolated activity.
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
fn synthetic_extensions_cover_every_cycle_peak_phase_and_rate() {
    for c in 0..4 {
        for peak in 64..=69 {
            let c = cycle(c, peak);
            for phase in 0..50 {
                for scale in [1, 2, 4] {
                    let n = extended(&c, phase, scale);
                    assert!(matches(&n), "peak={peak}, phase={phase}, scale={scale}");
                    check(&n, true);
                }
            }
        }
    }
}

#[test]
fn startup_does_not_supply_the_fifth_event() {
    let c = cycle(1, 64);
    for count in [5, 6] {
        let mut n = [UNKNOWN; BINS];
        for i in 0..count {
            n[i * 50..(i + 1) * 50].copy_from_slice(&c);
        }
        check(&n, count == 6); // Five displayed cycles include startup: only four qualify.
    }
}

#[test]
fn equal_cycle_totals_do_not_replace_concentrated_recovery() {
    let c = cycle(1, 64);
    let mut smeared = c.clone();
    let total: u32 = c[11..21].iter().sum();
    for i in 0..10 {
        smeared[11 + i] = total / 10 + u32::from(i < total as usize % 10);
    }
    assert_eq!(smeared.iter().sum::<u32>(), c.iter().sum());
    check(&extended(&smeared, 0, 1), false);
}

#[test]
fn counterexamples_preserve_the_measured_ordinary_bins() {
    for peak in [64, 69] {
        for kind in 0..7 {
            let mut c = cycle(1, peak);
            match kind {
                0 => {
                    c[11] = 6;
                    c[12] = 6;
                } // On/off without catch-up.
                1 => c[12] *= 3,            // Unrelated excess burst.
                2 => c[..11].fill(6),       // Burst without silence.
                3 => c[..11].fill(UNKNOWN), // Missing reports are not silence.
                4 => c[12] = UNKNOWN,       // Peak was not observed.
                5 => c[13] = 0,             // Third recovery bin must be nonzero.
                6 => {
                    c[11] = 6;
                    c[12] = 6;
                    c[18] = peak;
                } // Late burst.
                _ => unreachable!(),
            }
            check(&extended(&c, 0, 1), false);
        }
    }
}

#[test]
fn gap_inside_required_evidence_rejects_but_outside_does_not() {
    let c = cycle(1, 69);
    let mut n = [UNKNOWN; BINS];
    for i in 0..6 {
        n[i * 50..(i + 1) * 50].copy_from_slice(&c);
    }
    n[2] = UNKNOWN; // Startup silence is not needed.
    check(&n, true);
    for bin in [49, 50, 61, 62, 63, 80, 200] {
        let mut missing = n;
        missing[bin] = UNKNOWN;
        check(&missing, false);
    }
}
