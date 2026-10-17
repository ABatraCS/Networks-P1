//! Placed paths: the per-path /32 entries, the acknowledgement the owner
//! waits for, the switch to tagging, and how destinations are learned.

use switch_program_sdk::*;

use super::{greeting, put, switch_with};
use crate::OurSwitch;
use crate::control::OwnPath;
use crate::dataplane::{T_CUST, T_ROUTE, tag_id};
use crate::lsa::{Lsa, Row};

const DEST: u32 = 0x0a00_0900;

/// Later than an action takes to land.
const ACK_LATER: u64 = 3_000_000;

/// A row for `slot`, bound for `DEST`, advertised along `path`.
fn row(slot: u8, path: &[u32]) -> Row {
    Row { slot, dest: DEST, path: path.to_vec() }
}

/// The data plane's `a0[slot + 65]` read back on a greeting: customer
/// `slot` has sent to `dest`.
fn learn_dest(s: &mut OurSwitch, slot: u32, dest: u32) {
    s.on_greeting(&PuntEvent { ip_dst: 65 + slot, ip_src: dest | 7, ..greeting(10, 1, 2) }, &mut Vec::new());
}

/// Switch 0 with `n` customers (slot k is 10.0.k.0/24 on port 99 + k,
/// 5 Mbit/s) and live 10 Mbit/s links to 1 (port 10) and 2 (port 11).
/// Customer 1 has sent to `DEST`.
fn owner_of(n: u8) -> OurSwitch {
    let customer = |k: u8| Customer {
        prefix_addr: 0x0a00_0000 | (k as u32) << 8,
        prefix_len: 24,
        cca: Cca::Aimd,
        ask_bps: Some(5_000_000),
    };
    let ports: Vec<u16> = (1..=n as u16).map(|k| 99 + k).collect();
    let (mut s, _) = OurSwitch::init_with(InitInput {
        switch_id: 0,
        local_ports: [vec![10, 11], ports.clone()].concat(),
        port_capacity_bps: [vec![10_000_000; 2], vec![1_000_000_000; n as usize]].concat(),
        customers: (1..=n).map(customer).collect(),
    });
    s.on_greeting(&greeting(10, 1, 1), &mut Vec::new());
    s.on_greeting(&greeting(11, 2, 1), &mut Vec::new());
    for (k, port) in (1..=n as u32).zip(ports) {
        s.on_data(&super::data(port, 0x0a00_0005 | k << 8));
    }
    learn_dest(&mut s, 1, DEST);
    s
}

/// Switch 0 with one customer (slot 1, 10.0.1.0/24) on port 100.
fn owner() -> OurSwitch {
    owner_of(1)
}

/// An advertisement from `origin` with `(neighbour, Mbit/s)` links.
fn put_caps(s: &mut OurSwitch, origin: u32, neighbours: &[(u32, u16)], prefixes: &[(u32, u8)]) {
    let seq = s.lsdb.get(&origin).map_or(1, |l| l.seq + 1);
    s.lsdb.insert(origin, Lsa { seq, neighbours: neighbours.to_vec(), prefixes: prefixes.to_vec(), ..Lsa::default() });
}

/// The T_CUST deletes and installs in `out`, as (is install, entry id, key).
fn cust_actions(out: &[Action]) -> Vec<(bool, u64, u64)> {
    out.iter()
        .filter_map(|a| match a {
            Action::DeleteTableEntry { table_id, entry_id } if table_id.0 == T_CUST => Some((false, entry_id.0, 0)),
            Action::InstallTableEntry { table_id, entry } if table_id.0 == T_CUST => Some((true, entry.id.0, entry.key)),
            _ => None,
        })
        .collect()
}

/// Switch 1 sits on owner 0's path 0-1-2-3 for slot 1, but not on its
/// path 0-5-3 for slot 2. It forwards slot 1's tag (65) toward 2 by a /32,
/// installs nothing for slot 2, and acknowledges only slot 1, and only
/// once its install has had time to land.
#[test]
fn a_transit_switch_installs_only_the_paths_through_it() {
    let mut s = switch_with(1, &[(10, 0), (11, 2), (12, 5)]);
    put(&mut s, 0, &[1, 5], &[(0x0a00_0100, 24)]);
    s.lsdb.get_mut(&0).unwrap().rows = vec![row(1, &[0, 1, 2, 3]), row(2, &[0, 5, 3])];

    let desired = s.compute_desired();
    assert_eq!(tag_id(1), 65);
    assert_eq!(desired.get(&(DEST | tag_id(1) as u32)), Some(&(32, 11)));
    assert!(!desired.contains_key(&(DEST | tag_id(2) as u32)));
    assert_eq!(desired.iter().filter(|(_, (len, _))| *len == 32).count(), 1);

    s.spf_dirty = true;
    let mut out = Vec::new();
    s.reconcile(&mut out);
    let key = (DEST | 65) as u64;
    assert!(out.iter().any(|a| matches!(a,
        Action::InstallTableEntry { table_id, entry } if table_id.0 == T_ROUTE && entry.id.0 == key && entry.key == key && entry.prefix_len == 32)));

    s.note_placements(1_000);
    s.promote_placed(2_000); // not landed yet
    assert!(s.placed.is_empty());
    s.promote_placed(1_000 + 2_000_000);
    assert_eq!(s.placed.iter().copied().collect::<Vec<_>>(), vec![(0, 1)]);
}

/// The owner keeps its untagged T_CUST entry (id = slot) until every
/// switch on the path, itself included, acknowledges; then it re-installs
/// the entry under id slot + 64, delete first.
#[test]
fn the_owner_tags_only_after_every_path_switch_acknowledges() {
    let mut s = owner();
    assert_eq!(s.load.dest.get(&1), Some(&DEST));
    s.own_paths.insert(1, OwnPath { dest: DEST, path: vec![0, 1, 3], tagged: false });
    put(&mut s, 1, &[0, 3], &[]);
    put(&mut s, 3, &[1], &[(DEST, 24)]);

    // Our own /32 goes in and lands.
    s.spf_dirty = true;
    s.reconcile(&mut Vec::new());
    s.note_placements(0);
    s.promote_placed(ACK_LATER);
    assert!(s.placed.contains(&(0, 1)));

    // Switch 1 has acknowledged, 3 has not: no retag.
    s.lsdb.get_mut(&1).unwrap().placed = vec![(0, 1)];
    let mut out = Vec::new();
    s.confirm_tags(&mut out);
    assert!(cust_actions(&out).is_empty());
    assert!(!s.own_paths[&1].tagged);

    // An acknowledgement of another customer, or of another owner's, does
    // not count either.
    s.lsdb.get_mut(&3).unwrap().placed = vec![(0, 2), (7, 1)];
    s.confirm_tags(&mut out);
    assert!(cust_actions(&out).is_empty());

    s.lsdb.get_mut(&3).unwrap().placed = vec![(0, 1)];
    let mut out = Vec::new();
    s.confirm_tags(&mut out);
    assert_eq!(cust_actions(&out), vec![(false, 1, 0), (true, 65, 0x0a00_0100)]);
    assert!(s.own_paths[&1].tagged);

    // Done is done.
    let mut out = Vec::new();
    s.confirm_tags(&mut out);
    assert!(cust_actions(&out).is_empty());
}

/// Square 0-1-3 / 0-2-3. Customer 1 is placed on the widest path, 0-1-3
/// (lower ids win the tie). Then link 1-3 drops to 2 Mbit/s and customer
/// 2's destination is learned: customer 2 takes 0-2-3, and customer 1
/// stays where it was, though the rule would now put it on 0-2-3 too.
#[test]
fn a_placed_customer_is_never_replaced_when_another_destination_is_learned_later() {
    let mut s = owner_of(2);
    put_caps(&mut s, 1, &[(0, 10), (3, 10)], &[]);
    put_caps(&mut s, 2, &[(0, 10), (3, 10)], &[]);
    put_caps(&mut s, 3, &[(1, 10), (2, 10)], &[(DEST, 24)]);
    s.te_dirty = true;
    s.place();
    assert_eq!(s.own_rows(), vec![row(1, &[0, 1, 3])]);

    put_caps(&mut s, 1, &[(0, 10), (3, 2)], &[]);
    put_caps(&mut s, 3, &[(1, 2), (2, 10)], &[(DEST, 24)]);
    learn_dest(&mut s, 2, DEST);
    assert!(s.te_dirty);
    s.place();
    assert_eq!(s.own_rows(), vec![row(1, &[0, 1, 3]), row(2, &[0, 2, 3])]);

    // A new destination for an already placed customer moves nothing.
    learn_dest(&mut s, 1, 0x0a00_0a00);
    s.place();
    assert_eq!(s.own_rows(), vec![row(1, &[0, 1, 3]), row(2, &[0, 2, 3])]);
}

/// The greeting rotation covers the byte counts 0..=customers and then
/// the destination slots 65..=65+customers; a destination read back is
/// kept as its /24 and, for our own customer, triggers a placement.
#[test]
fn greetings_rotate_over_counts_and_destinations() {
    let mut s = owner();
    let mut seen = Vec::new();
    for t in 0..4 {
        s.tick = t;
        let mut out = Vec::new();
        s.greet(&mut out);
        let Action::InjectPacket { ip_dst, .. } = &out[0] else { panic!("a greeting") };
        seen.push(*ip_dst);
    }
    assert_eq!(seen, vec![0, 1, 65, 66]);

    assert_eq!(s.load.dest.get(&1), Some(&DEST));
    s.te_dirty = false;
    s.on_greeting(&PuntEvent { ip_dst: 66, ip_src: DEST | 9, ..greeting(10, 1, 3) }, &mut Vec::new());
    assert!(!s.te_dirty, "same /24, no news");
    s.on_greeting(&PuntEvent { ip_dst: 66, ip_src: 0x0a00_0a01, ..greeting(10, 1, 4) }, &mut Vec::new());
    assert_eq!(s.load.dest.get(&1), Some(&0x0a00_0a00));
    assert!(s.te_dirty);
}
