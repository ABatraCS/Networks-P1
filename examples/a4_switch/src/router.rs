//! Helpers for an A4 switch program: turn the A4 init information into a
//! forwarding table for one switch, given how to rank offered routes.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use switch_program_sdk::wire::{A4InfoW, A4RouteW};
use switch_program_sdk::*;

pub const T_ROUTE: u32 = 1;
pub const T_CLASS: u32 = 2;
pub const T_PROTO: u32 = 3;
pub const PROTO_HELLO: u8 = 89;
pub const CTRL_IP: u32 = 0xe000_0005;

const PAID_EXIT: u64 = 1 << 37;
const BUYER_PORT: u64 = 1 << 38;

// Round 9 per-crossing sales without an on-time clause. Match the actual
// ingress attachment and its platform relation, which distinguish W3/W4.
const VOLUME_BUYERS: &[(u32, u32, u8)] = &[
    (5, 6, wire::A4_PEER),       // #1531
    (5, 8, wire::A4_PEER),       // #1614
    (5, 22, wire::A4_CUSTOMER),  // #2048
    (5, 26, wire::A4_CUSTOMER),  // #2047
    (29, 25, wire::A4_CUSTOMER), // #2179
    (29, 31, wire::A4_CUSTOMER), // #1616
    (13, 9, wire::A4_CUSTOMER),  // #2180; W3 AS9 is a peer
    (13, 18, wire::A4_CUSTOMER), // #2212; W3 AS18 is a peer
];

pub fn buyer_drop_entries(info: &A4InfoW, me: u32) -> Vec<TableEntry> {
    if cfg!(feature = "source-fairness") {
        return vec![];
    }
    info.borders.iter()
        .filter(|b| b.switch == me && VOLUME_BUYERS.contains(&(info.as_id, b.peer_as, b.rel)))
        .map(|b| {
            let key = BUYER_PORT | u64::from(b.port);
            TableEntry { id: wire::EntryIdW(key), key, prefix_len: 64, priority: 0, action: TableAction::Drop }
        })
        .collect()
}

/// Control packets are punted by protocol, then a route by destination, a
/// queue by class, and at last a sample entry is looked up (a hit marks the
/// packet for a trace) or a probe is sent. Sampling shares the fourth stage
/// so the pipeline stays at four stages. So does the Tier-1 drop
/// (`tier1.rs`): after the mark, a packet whose route entry carries
/// `tier1::FLAG` looks up `tier1::KEY | dscp`, and a hit drops it. And so
/// does the shared-cache gate (`cache_gate.rs`): stage three builds
/// `cache_gate::key(ip_src, ip_dst)` into m14, and stage four looks it up
/// after the Tier-1 drop; a hit (a blocked partner) drops the packet.
const PIPELINE: &str = "
            stage alu=12 mem=1
                const   r3, 0
                storem  m0, r3
                storem  m1, r3
                storem  m2, r3
                storem  m10, r3
                storem  m11, r3
                storem  m12, r3
                load    r0, ip_proto
                load    r4, ingress_port
                add     r4, r4, r4
                add     r4, r4, r4
                add     r4, r4, r4
                add     r4, r4, r4
                add     r4, r4, r4
                add     r4, r4, r4
                add     r4, r4, r4
                add     r4, r4, r4
                or      r0, r0, r4
                table   t3, r0 -> m0
            stage alu=4 mem=1
                loadm   r0, m10
                bif     r0 -> 4
                load    r1, ip_dst
                table   t1, r1 -> m1
                noop
            stage alu=15 mem=1
                loadm   r0, m10
                bif     r0 -> 22
                load    r2, ip_dscp
                table   t2, r2 -> m2
                load    r3, ip_dst
                const   r4, 16711680
                and     r3, r3, r4
                add     r3, r3, r3
                add     r3, r3, r3
                add     r3, r3, r3
                add     r3, r3, r3
                add     r3, r3, r3
                add     r3, r3, r3
                add     r3, r3, r3
                add     r3, r3, r3
                load    r5, ip_src
                const   r6, 16760832
                and     r5, r5, r6
                or      r3, r3, r5
                const   r6, 17179869184
                or      r3, r3, r6
                storem  m14, r3
                noop
            stage alu=22 mem=4
                loadm   r0, m10
                bif     r0 -> 33
                load    r1, ingress_port
                add     r1, r1, r1
                add     r1, r1, r1
                add     r1, r1, r1
                add     r1, r1, r1
                add     r1, r1, r1
                add     r1, r1, r1
                add     r1, r1, r1
                add     r1, r1, r1
                load    r2, ip_dscp
                or      r1, r1, r2
                const   r3, 4294967296
                or      r1, r1, r3
                table   t4, r1 -> m12
                loadm   r9, m12
                const   r10, 0
                eq      r11, r9, r10
                bif     r11 -> 21
                mark_trace
                loadm   r5, m1
                and     r5, r5, r3
                eq      r7, r5, r10
                bif     r7 -> 29
                add     r5, r5, r5
                or      r5, r5, r2
                table   t4, r5 -> m13
                noop
                loadm   r6, m14
                table   t4, r6 -> m15
                const   r4, 1
                bif     r4 -> 46
                load    r3, ingress_port
                load    r4, ip_src
                const   r8, 4294901760
                and     r4, r4, r8
                or      r5, r3, r4
                table   t4, r5 -> m11
                loadm   r6, m11
                bif     r6 -> 42
                drop
                const   r7, 0
                store   ttl, r7
                queue   0
                mark_trace
                noop
";

/// The port at `me` toward `to` inside the AS, avoiding `down` links
/// (given as (switch, port) at either end).
pub fn next_hop(info: &A4InfoW, me: u32, to: u32, down: &BTreeSet<(u32, u16)>) -> Option<u16> {
    if me == to {
        return None;
    }
    // BFS from `to` back to `me`; the first hop is the neighbour of `me`
    // that is one step closer.
    let mut dist: BTreeMap<u32, u32> = BTreeMap::from([(to, 0)]);
    let mut q = VecDeque::from([to]);
    while let Some(s) = q.pop_front() {
        for l in &info.internal {
            if down.contains(&(l.a, l.a_port)) || down.contains(&(l.b, l.b_port)) {
                continue;
            }
            let n = if l.a == s {
                l.b
            } else if l.b == s {
                l.a
            } else {
                continue;
            };
            if !dist.contains_key(&n) {
                dist.insert(n, dist[&s] + 1);
                q.push_back(n);
            }
        }
    }
    let mine = *dist.get(&me)?;
    info.internal
        .iter()
        .filter(|l| !down.contains(&(l.a, l.a_port)) && !down.contains(&(l.b, l.b_port)))
        .filter_map(|l| {
            if l.a == me {
                Some((l.b, l.a_port))
            } else if l.b == me {
                Some((l.a, l.b_port))
            } else {
                None
            }
        })
        .filter(|(n, _)| dist.get(n).is_some_and(|d| *d + 1 == mine))
        .map(|(_, p)| p)
        .min()
}

/// Hop distance inside the AS from `me` to `to`, or None.
pub fn inside(info: &A4InfoW, me: u32, to: u32, down: &BTreeSet<(u32, u16)>) -> Option<u32> {
    let mut cur = me;
    let mut n = 0;
    while cur != to {
        let p = next_hop(info, cur, to, down)?;
        let l = info
            .internal
            .iter()
            .find(|l| (l.a == cur && l.a_port == p) || (l.b == cur && l.b_port == p))?;
        cur = if l.a == cur { l.b } else { l.a };
        n += 1;
        if n > 64 {
            return None;
        }
    }
    Some(n)
}

/// The forwarding table at `me`: (addr, len, port) for every own prefix
/// and every prefix some route offers. `rank` orders a prefix's offered
/// routes (lower first) and may refuse one with None; the first that can
/// be reached inside the AS wins.
pub fn table(
    info: &A4InfoW,
    me: u32,
    down: &BTreeSet<(u32, u16)>,
    rank: impl Fn(&A4RouteW, u32) -> Option<u64>,
) -> Vec<(u32, u8, u16)> {
    table_with_paid_routes(info, me, down, rank).0
}

pub fn table_with_paid_routes(
    info: &A4InfoW,
    me: u32,
    down: &BTreeSet<(u32, u16)>,
    rank: impl Fn(&A4RouteW, u32) -> Option<u64>,
) -> (Vec<(u32, u8, u16)>, BTreeSet<(u32, u8)>) {
    let mut out = Vec::new();
    let mut paid = BTreeSet::new();
    for p in &info.own {
        if p.switch == me {
            out.push((p.addr, p.len, p.port));
        } else if let Some(port) = next_hop(info, me, p.switch, down) {
            out.push((p.addr, p.len, port));
        }
    }
    let mut by_prefix: BTreeMap<(u32, u8), Vec<&A4RouteW>> = BTreeMap::new();
    for r in &info.routes {
        if down.contains(&(r.switch, r.port)) {
            continue;
        }
        by_prefix.entry((r.addr, r.len)).or_default().push(r);
    }
    for ((addr, len), rs) in by_prefix {
        if out.iter().any(|&(a, l, _)| a == addr && l == len) {
            continue;
        }
        let mut ranked: Vec<(u64, u32, u16, &A4RouteW)> = rs
            .into_iter()
            .filter_map(|r| {
                let d = inside(info, me, r.switch, down)?;
                Some((rank(r, d)?, r.switch, r.port, r))
            })
            .collect();
        ranked.sort_by_key(|(k, s, p, _)| (*k, *s, *p));
        if let Some(&(_, s, p, route)) = ranked.first() {
            let port = if s == me {
                p
            } else {
                next_hop(info, me, s, down).unwrap()
            };
            out.push((addr, len, port));
            if route.rel == wire::A4_PROVIDER
                || (route.rel == wire::A4_BACKUP && route.as_path.last() == Some(&info.as_id))
            {
                paid.insert((addr, len));
            }
        }
    }
    (out, paid)
}

/// The usual pipeline: control packets punted by protocol, then a route by
/// destination, then a queue by class.
/// `gate` holds the shared-cache gate's drop entries (`cache_gate::entries`).
pub fn setup(routes: &[(u32, u8, u16)], tier1: &BTreeSet<(u32, u8)>, gate: Vec<TableEntry>) -> ProgramSetup {
    setup_with(routes, tier1, gate, None)
}

/// Stage three's tail on the two W1 microwave switches (`microwave.rs`):
/// for a packet whose route entry carries `microwave::FLAG` (bit 36) in m1,
/// look up `microwave::KEY (bit 35) | dst AS << 24 | src AS << 16 | dscp` in
/// the class table, reusing the cache-gate key in r3 (dst AS already moved
/// up eight bits, src AS in place) and the DSCP in r2. A hit sets the queue.
const MICROWAVE_TAIL: &str = "
                loadm   r7, m1
                const   r8, 68719476736
                and     r7, r7, r8
                const   r9, 0
                eq      r7, r7, r9
                bif     r7 -> 34
                const   r8, 4294901760
                and     r7, r3, r8
                or      r7, r7, r2
                const   r8, 34359738368
                or      r7, r7, r8
                table   t2, r7 -> m16
                noop
";

/// The pipeline: `PIPELINE` itself, or with the microwave tail in stage
/// three (still four stages; stage three 35 instructions, 24 ALU, 2 lookups).
pub fn pipeline(microwave: bool) -> String {
    if !microwave {
        return PIPELINE.to_string();
    }
    let header = "stage alu=15 mem=1";
    let branch = "bif     r0 -> 22";
    let tail = "storem  m14, r3\n                noop\n";
    for part in [header, branch, tail] {
        assert_eq!(PIPELINE.matches(part).count(), 1, "stage three changed: {part}");
    }
    PIPELINE
        .replace(header, "stage alu=24 mem=2")
        .replace(branch, "bif     r0 -> 34")
        .replace(tail, &format!("storem  m14, r3{MICROWAVE_TAIL}"))
}

/// `setup`, plus the microwave queue plan on the two W1 link switches.
pub fn setup_with(
    routes: &[(u32, u8, u16)],
    tier1: &BTreeSet<(u32, u8)>,
    gate: Vec<TableEntry>,
    microwave: Option<&crate::microwave::Plan>,
) -> ProgramSetup {
    setup_costed(routes, tier1, &BTreeSet::new(), gate, vec![], microwave)
}

pub fn setup_costed(
    routes: &[(u32, u8, u16)],
    tier1: &BTreeSet<(u32, u8)>,
    paid: &BTreeSet<(u32, u8)>,
    gate: Vec<TableEntry>,
    buyer_drops: Vec<TableEntry>,
    microwave: Option<&crate::microwave::Plan>,
) -> ProgramSetup {
    let mw_entries = microwave.map(|p| p.entries()).unwrap_or_default();
    let mw_port = microwave.map(|p| p.port);
    let mut setup = ProgramSetup::new();
    setup.declare_table(T_PROTO, MatchKind::Exact, 65536);
    setup.declare_table(T_ROUTE, MatchKind::Lpm, 4096);
    setup.declare_table(T_CLASS, MatchKind::Exact, 64 + mw_entries.len() as u32);
    setup.declare_table(crate::border::T_PROBE, MatchKind::Exact, 4096);
    let mut program = pipeline(microwave.is_some());
    if !buyer_drops.is_empty() {
        // The nine inserted instructions begin at 31. Move the control
        // branch and both targets beyond the insertion by nine instructions.
        program = program.replace("stage alu=22 mem=4", "stage alu=27 mem=5")
            .replace("bif     r0 -> 33", "bif     r0 -> 42")
            .replace("bif     r4 -> 46", "bif     r4 -> 55")
            .replace("bif     r6 -> 42", "bif     r6 -> 51")
            .replace("table   t4, r6 -> m15\n", &format!("table   t4, r6 -> m15\n\
                loadm   r5, m1\n\
                const   r4, {}\n\
                and     r5, r5, r4\n\
                eq      r5, r5, r10\n\
                bif     r5 -> 40\n\
                load    r1, ingress_port\n\
                const   r4, {BUYER_PORT}\n\
                or      r1, r1, r4\n\
                table   t4, r1 -> m17\n", PAID_EXIT | crate::tier1::FLAG));
    }
    setup.set_program(text::parse_tiny_program(&program).unwrap());
    for (i, &(addr, len, port)) in routes.iter().enumerate() {
        let id = costed_route_id(1000 + i as u64, tier1, paid, addr, len, port, mw_port);
        setup.add_entry(T_ROUTE, route_entry(id, addr, len, port));
    }
    for entry in mw_entries {
        setup.add_entry(T_CLASS, entry);
    }
    for entry in crate::tier1::entries(crate::tier1::DROP) {
        setup.add_entry(crate::border::T_PROBE, entry);
    }
    for entry in gate.into_iter().chain(buyer_drops) {
        setup.add_entry(crate::border::T_PROBE, entry);
    }
    // Always set the queue: packet metadata can survive another switch.
    // Control packets are punted above; locally injected control uses q0.
    for class in 0..64u64 {
        let queue = crate::queues::class_queue(class as u8);
        setup.add_entry(
            T_CLASS,
            TableEntry {
                id: wire::EntryIdW(10 + class),
                key: class,
                prefix_len: 8,
                priority: 0,
                action: TableAction::SetQueue {
                    queue: wire::QueueIdW(queue),
                },
            },
        );
    }
    setup
}

pub fn route_entry(id: u64, addr: u32, len: u8, port: u16) -> TableEntry {
    TableEntry {
        id: wire::EntryIdW(id),
        key: addr as u64,
        prefix_len: len,
        priority: 0,
        action: TableAction::SetEgress {
            port: wire::PortIdW(port),
        },
    }
}

/// Replace the installed table `old` (with entry ids) by `new`.
pub fn reinstall(
    old: &mut Vec<(u64, u32, u8, u16)>,
    new: &[(u32, u8, u16)],
    next_id: &mut u64,
    tier1: &BTreeSet<(u32, u8)>,
) -> Vec<Action> {
    reinstall_with(old, new, next_id, tier1, None)
}

/// A route entry's id: Tier-1 flag by prefix, microwave flag by port.
pub fn route_id(n: u64, tier1: &BTreeSet<(u32, u8)>, addr: u32, len: u8, port: u16, mw: Option<u16>) -> u64 {
    costed_route_id(n, tier1, &BTreeSet::new(), addr, len, port, mw)
}

pub fn costed_route_id(n: u64, tier1: &BTreeSet<(u32, u8)>, paid: &BTreeSet<(u32, u8)>, addr: u32, len: u8, port: u16, mw: Option<u16>) -> u64 {
    let id = crate::microwave::flag(crate::tier1::route_id(n, tier1, addr, len), port, mw);
    if paid.contains(&(addr, len)) { id | PAID_EXIT } else { id }
}

/// `reinstall`, flagging routes that leave on the microwave port `mw`.
pub fn reinstall_with(
    old: &mut Vec<(u64, u32, u8, u16)>,
    new: &[(u32, u8, u16)],
    next_id: &mut u64,
    tier1: &BTreeSet<(u32, u8)>,
    mw: Option<u16>,
) -> Vec<Action> {
    reinstall_costed(old, new, next_id, tier1, &BTreeSet::new(), mw)
}

pub fn reinstall_costed(
    old: &mut Vec<(u64, u32, u8, u16)>,
    new: &[(u32, u8, u16)],
    next_id: &mut u64,
    tier1: &BTreeSet<(u32, u8)>,
    paid: &BTreeSet<(u32, u8)>,
    mw: Option<u16>,
) -> Vec<Action> {
    let mut out = Vec::new();
    let want: BTreeMap<(u32, u8), u16> = new.iter().map(|&(a, l, p)| ((a, l), p)).collect();
    let mut keep = Vec::new();
    for &(id, a, l, p) in old.iter() {
        if want.get(&(a, l)) == Some(&p) && (id & PAID_EXIT != 0) == paid.contains(&(a, l)) {
            keep.push((id, a, l, p));
        } else {
            out.push(actions::delete_entry(T_ROUTE, id));
        }
    }
    for (&(a, l), &p) in &want {
        if !keep.iter().any(|&(_, ka, kl, _)| ka == a && kl == l) {
            *next_id += 1;
            let id = costed_route_id(*next_id, tier1, paid, a, l, p, mw);
            out.push(actions::install_entry(T_ROUTE, route_entry(id, a, l, p)));
            keep.push((id, a, l, p));
        }
    }
    *old = keep;
    out
}

/// This switch's internal ports: the ones whose link stays inside the AS.
pub fn internal_ports(info: &A4InfoW, me: u32) -> Vec<u16> {
    let mut v: Vec<u16> = info
        .internal
        .iter()
        .filter_map(|l| {
            if l.a == me {
                Some(l.a_port)
            } else if l.b == me {
                Some(l.b_port)
            } else {
                None
            }
        })
        .collect();
    v.sort_unstable();
    v
}

/// Ports that leave the AS or reach an app: every port that is not internal.
pub fn edge_ports(info: &A4InfoW, me: u32) -> Vec<u16> {
    let mut v: Vec<u16> = info
        .borders
        .iter()
        .filter(|b| b.switch == me)
        .map(|b| b.port)
        .collect();
    v.extend(info.own.iter().filter(|p| p.switch == me).map(|p| p.port));
    v.sort_unstable();
    v.dedup();
    v
}
