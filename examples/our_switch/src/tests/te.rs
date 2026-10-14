//! The switch's copy of the grader's placement (`crate::te`) against the
//! simulator's own, as printed by
//! `cargo run --bin te_oracle -- <world> 1 --min-ask-mbps 1` (PLAN_TE.md
//! step 0, C24). The topologies are typed in from the world files.

use std::collections::BTreeMap;

use crate::te::{TeInput, placement};

const M: u64 = 1_000_000;

/// Adjacency and directed capacities from undirected `(a, b, Mbit/s)` links.
fn graph(links: &[(u32, u32, u64)]) -> (BTreeMap<u32, Vec<u32>>, BTreeMap<(u32, u32), u64>) {
    let mut adj: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut cap = BTreeMap::new();
    for &(a, b, mbps) in links {
        adj.entry(a).or_default().push(b);
        adj.entry(b).or_default().push(a);
        cap.insert((a, b), mbps * M);
        cap.insert((b, a), mbps * M);
    }
    (adj, cap)
}

fn place(links: &[(u32, u32, u64)], customers: &[Option<(u32, u32, Option<u64>)>]) -> BTreeMap<usize, Vec<u32>> {
    let (adj, cap_bps) = graph(links);
    placement(&TeInput { adj: &adj, cap_bps: &cap_bps, customers })
}

/// worlds/practice/a2p2-dumb-003.toml at load 1. Oracle:
///
/// ```text
///   100   0->6   fortnite         0.40     4  (shortest, tiny)  [3]
///   102   2->4   amazon           7.00     2  2-0-5-4 (6)  [3]
///   105   5->7   steam             inf     3  5-0-8-7 (6)  [2 +1]
///   106   6->0   fortnite         0.40     4  (shortest, tiny)  [3]
///   108   8->9   netflix          4.50     4  8-7-1-6-9 (10)  [4]
/// ```
#[test]
fn placement_matches_oracle_on_dumb_003() {
    let links = [
        (1, 5, 2),
        (0, 8, 10),
        (9, 6, 10),
        (3, 2, 10),
        (1, 7, 10),
        (2, 0, 10),
        (4, 9, 10),
        (8, 7, 10),
        (5, 4, 10),
        (5, 0, 6),
        (7, 3, 10),
        (6, 1, 10),
    ];
    let customers = [
        Some((0, 6, Some(400_000))),   // 100 fortnite
        Some((2, 4, Some(7 * M))),     // 102 amazon
        Some((5, 7, None)),            // 105 steam
        Some((6, 0, Some(400_000))),   // 106 fortnite
        Some((8, 9, Some(4_500_000))), // 108 netflix
    ];
    let want = BTreeMap::from([
        (1, vec![2, 0, 5, 4]),
        (2, vec![5, 0, 8, 7]),
        (4, vec![8, 7, 1, 6, 9]),
    ]);
    assert_eq!(place(&links, &customers), want);
}

/// worlds/practice/a2p2-grid-006.toml at load 1. Oracle:
///
/// ```text
///   100   0->6   netflix          4.00     7  0-8-2-6 (10)  [3]
///   101   1->2   amazon           6.00     7  1-0-8-2 (10)  [3]
///   103   3->7   steam             inf     7  3-0-8-2-6-7 (10)  [3 +2]
///   104   4->9   janestreet       0.15     7  (shortest, tiny)  [3]
///   108   8->5   amazon           7.00     3  8-5 (10)  [1]
/// ```
#[test]
fn placement_matches_oracle_on_grid_006() {
    let links = [
        (0, 8, 10),
        (4, 1, 10),
        (5, 8, 10),
        (9, 2, 10),
        (7, 6, 10),
        (3, 5, 2),
        (4, 3, 10),
        (1, 0, 10),
        (9, 7, 10),
        (5, 9, 2),
        (2, 6, 10),
        (3, 0, 10),
        (8, 2, 10),
    ];
    let customers = [
        Some((0, 6, Some(4 * M))),   // 100 netflix
        Some((1, 2, Some(6 * M))),   // 101 amazon
        Some((3, 7, None)),          // 103 steam
        Some((4, 9, Some(150_000))), // 104 jane_street
        Some((8, 5, Some(7 * M))),   // 108 amazon
    ];
    let want = BTreeMap::from([
        (0, vec![0, 8, 2, 6]),
        (1, vec![1, 0, 8, 2]),
        (2, vec![3, 0, 8, 2, 6, 7]),
        (4, vec![8, 5]),
    ]);
    assert_eq!(place(&links, &customers), want);
}

/// A square 0-1-3 / 0-2-3: every 0->3 customer has the same two choices.
/// The unlimited customer is placed first although it comes second, so it
/// takes the tie (the first path); the finite one gets the other. A tiny
/// customer and one with no known destination are left out.
#[test]
fn unlimited_goes_first_and_tiny_and_unknown_are_left_out() {
    let links = [(0, 1, 10), (1, 3, 10), (0, 2, 10), (2, 3, 10)];
    let customers = [
        Some((0, 3, Some(5 * M))),   // finite
        Some((0, 3, None)),          // unlimited
        Some((0, 3, Some(999_999))), // tiny
        None,                        // destination unknown
    ];
    let want = BTreeMap::from([(0, vec![0, 2, 3]), (1, vec![0, 1, 3])]);
    assert_eq!(place(&links, &customers), want);
}
