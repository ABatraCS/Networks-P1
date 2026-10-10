//! The shortest-path search and the route-table diff.

use switch_program_sdk::*;

use super::{data, put, reap_all, switch_with};
use crate::dataplane::route_entry_id;

/// The square 0-1-2-3-0. From 0, the prefix on 2 is two hops either way;
/// the tie breaks on the lower neighbour id, so it leaves by the cable to 1.
#[test]
fn an_equal_cost_tie_breaks_on_the_lower_neighbour() {
    let mut s = switch_with(0, &[(1, 1), (2, 3)]);
    put(&mut s, 1, &[0, 2], &[]);
    put(&mut s, 2, &[1, 3], &[(0x0a00_0200, 24)]);
    put(&mut s, 3, &[2, 0], &[]);
    assert_eq!(s.compute_desired().get(&0x0a00_0200), Some(&(24, 1)));
}

/// The same square, but 1 has not yet named 0 back. That is a half-edge and
/// must not be crossed, so 2 is reached the long way round.
#[test]
fn a_half_edge_is_never_crossed() {
    let mut s = switch_with(0, &[(1, 1), (2, 3)]);
    put(&mut s, 1, &[2], &[]); // does not list 0
    put(&mut s, 2, &[1, 3], &[(0x0a00_0200, 24)]);
    put(&mut s, 3, &[2, 0], &[]);
    assert_eq!(s.compute_desired().get(&0x0a00_0200), Some(&(24, 2)));
}

/// When our own side of a link is down, nothing beyond it is routed, even
/// though we still hold the neighbour's advertisement saying it is fine.
#[test]
fn a_prefix_behind_a_dead_link_is_withdrawn() {
    let mut s = switch_with(0, &[(1, 1)]);
    put(&mut s, 1, &[0], &[(0x0a00_0100, 24)]);
    assert!(s.compute_desired().contains_key(&0x0a00_0100));

    reap_all(&mut s);
    assert!(!s.compute_desired().contains_key(&0x0a00_0100));
}

#[test]
fn the_answer_does_not_depend_on_insertion_order() {
    let mut a = switch_with(0, &[(1, 1), (2, 3)]);
    put(&mut a, 1, &[0, 2], &[]);
    put(&mut a, 2, &[1, 3], &[(0x0a00_0200, 24)]);
    put(&mut a, 3, &[2, 0], &[]);

    let mut b = switch_with(0, &[(1, 1), (2, 3)]);
    put(&mut b, 3, &[2, 0], &[]);
    put(&mut b, 2, &[1, 3], &[(0x0a00_0200, 24)]);
    put(&mut b, 1, &[0, 2], &[]);

    assert_eq!(a.compute_desired(), b.compute_desired());
}

/// Our own customer outranks anyone else claiming the same /24.
#[test]
fn our_own_prefix_cannot_be_taken_from_us() {
    let mut s = switch_with(0, &[(1, 1)]);
    s.on_data(&data(9, 0x0a00_0105));
    put(&mut s, 1, &[0], &[(0x0a00_0100, 24)]);
    assert_eq!(s.compute_desired().get(&0x0a00_0100), Some(&(24, 9)));
}

/// A reconcile against a table that already agrees emits nothing.
#[test]
fn an_agreeing_table_costs_no_actions() {
    let mut s = switch_with(0, &[(1, 1)]);
    put(&mut s, 1, &[0], &[(0x0a00_0100, 24)]);
    s.spf_dirty = true;
    let mut out = Vec::new();
    s.reconcile(&mut out);
    assert_eq!(out.len(), 1); // one install

    s.spf_dirty = true;
    let mut again = Vec::new();
    s.reconcile(&mut again);
    assert!(again.is_empty());
}

/// The route entry id is the prefix with the egress port in the low byte,
/// stored as port + 1 so that a route miss (id 0) names no port. A route
/// that changes port is deleted under the id it was installed with.
#[test]
fn a_route_that_moves_port_is_deleted_under_its_old_id() {
    let addr = 0x0a00_0200;
    let mut s = switch_with(0, &[(1, 1), (2, 3)]);
    put(&mut s, 1, &[0], &[(addr, 24)]);
    put(&mut s, 3, &[0], &[]);
    s.spf_dirty = true;
    let mut out = Vec::new();
    s.reconcile(&mut out);
    assert_eq!(route_entry_id(addr, 1), (addr as u64) << 8 | 2);
    assert_eq!(table_ops(&out), vec![(false, route_entry_id(addr, 1))]);

    put(&mut s, 1, &[0], &[]);
    put(&mut s, 3, &[0], &[(addr, 24)]);
    s.spf_dirty = true;
    let mut moved = Vec::new();
    s.reconcile(&mut moved);
    assert_eq!(table_ops(&moved), vec![(true, route_entry_id(addr, 1)), (false, route_entry_id(addr, 2))]);
}

/// Each route-table action in `out` as (is a delete, entry id).
fn table_ops(out: &[Action]) -> Vec<(bool, u64)> {
    out.iter()
        .filter_map(|a| match a {
            Action::DeleteTableEntry { entry_id, .. } => Some((true, entry_id.0)),
            Action::InstallTableEntry { entry, .. } => Some((false, entry.id.0)),
            _ => None,
        })
        .collect()
}
