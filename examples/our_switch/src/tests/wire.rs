//! The advertisement wire format.

use crate::lsa::{LSA_VERSION, Lsa, Row, decode, encode};

fn lsa(seq: u32, neighbours: &[u32], prefixes: &[(u32, u8)]) -> Lsa {
    let neighbours = neighbours.iter().map(|&n| (n, 10)).collect();
    Lsa { seq, neighbours, prefixes: prefixes.to_vec(), ..Lsa::default() }
}

/// An advertisement with every v4 field filled in.
fn full() -> Lsa {
    Lsa {
        rows: vec![
            Row { slot: 2, dest: 0x0a00_0900, path: vec![7, 3, 5] },
            Row { slot: 4, dest: 0x0a00_0300, path: vec![7, 8] },
        ],
        placed: vec![(5, 1), (9, 2)],
        ..lsa(42, &[1, 2, 3], &[(0x0a00_0100, 24), (0x0a00_0200, 24)])
    }
}

/// Version 4 with one fixed path per customer: a row is slot, dest, hop
/// count and the hops (6 + 4 per hop bytes); an acknowledgement is owner
/// and slot (5 bytes).
#[test]
fn a_round_trip_survives() {
    let sent = full();
    let b = encode(7, &sent);
    assert_eq!(b.len(), 13 + 3 * 6 + 2 * 5 + (6 + 3 * 4) + (6 + 2 * 4) + 2 * 5);
    assert_eq!(decode(&b), Some((7, sent)));
}

/// Every truncation has to be refused rather than panic: a panic in the
/// decoder kills the program for the whole run.
#[test]
fn every_truncation_is_refused_without_panicking() {
    let b = encode(7, &full());
    for i in 0..b.len() {
        assert!(decode(&b[..i]).is_none(), "prefix of length {i} decoded");
    }
    assert!(decode(&b).is_some());
}

#[test]
fn a_wrong_version_is_refused() {
    let mut b = encode(7, &lsa(1, &[1], &[]));
    assert_eq!(b[0], LSA_VERSION);
    b[0] = 3; // bare neighbour ids, no rows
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
