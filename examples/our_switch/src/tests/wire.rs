//! The advertisement wire format.

use crate::lsa::{LSA_VERSION, Lsa, decode, encode};

fn lsa(seq: u32, neighbours: &[u32], prefixes: &[(u32, u8)]) -> Lsa {
    Lsa { seq, neighbours: neighbours.to_vec(), prefixes: prefixes.to_vec() }
}

#[test]
fn a_round_trip_survives() {
    let sent = lsa(42, &[1, 2, 3], &[(0x0a00_0100, 24), (0x0a00_0200, 24)]);
    assert_eq!(decode(&encode(7, &sent)), Some((7, sent)));
}

/// Every truncation has to be refused rather than panic: a panic in the
/// decoder kills the program for the whole run.
#[test]
fn every_truncation_is_refused_without_panicking() {
    let b = encode(7, &lsa(42, &[1, 2, 3], &[(0x0a00_0100, 24)]));
    for i in 0..b.len() {
        assert!(decode(&b[..i]).is_none(), "prefix of length {i} decoded");
    }
    assert!(decode(&b).is_some());
}

#[test]
fn a_wrong_version_is_refused() {
    let mut b = encode(7, &lsa(1, &[1], &[]));
    assert_eq!(b[0], LSA_VERSION);
    b[0] = 2; // the distance-vector format
    assert!(decode(&b).is_none());
}

/// A zero-length prefix would match every address; a zero address collides
/// with the entry id that reads as a table miss. Both are dropped, and the
/// rest of the advertisement still counts.
#[test]
fn unusable_prefixes_are_dropped_not_trusted() {
    let b = encode(7, &lsa(1, &[1], &[(0x0a00_0100, 0), (0, 24), (0x0a00_0200, 33), (0x0a00_0300, 24)]));
    let (_, got) = decode(&b).expect("valid");
    assert_eq!(got.prefixes, vec![(0x0a00_0300, 24)]);
}
