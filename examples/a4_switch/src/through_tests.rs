use crate::through;
use switch_program_sdk::wire::*;
use switch_program_sdk::*;

fn route(dest: u32, as_path: Vec<u32>, rel: u8) -> A4RouteW {
    A4RouteW { addr: 0x0a00_0000 | dest << 16, len: 16, switch: 51, port: 2, rel, as_path, med: 0 }
}

fn seat(as_id: u32, routes: Vec<A4RouteW>) -> A4InfoW {
    A4InfoW { as_id, switches: vec![], internal: vec![], borders: vec![], own: vec![], routes, queue_bytes: 12_500 }
}

/// W1 as AS5: Bmobile (AS6, per-Mb buyer labelled peer), network (AS8, signed
/// buyer labelled peer), jknetwork (AS23, on-time customer) with its customer
/// AS30, a plain peer AS7 and the provider AS27. AS12 has no route (Tier-1).
fn w1() -> A4InfoW {
    seat(
        5,
        vec![
            route(6, vec![6], A4_PEER),
            route(8, vec![8], A4_PEER),
            route(23, vec![23], A4_CUSTOMER),
            route(30, vec![23, 30], A4_CUSTOMER),
            route(7, vec![7], A4_PEER),
            route(27, vec![27], A4_PROVIDER),
        ],
    )
}

fn dropped(info: &A4InfoW, src: u32, dst: u32) -> bool {
    let entries = through::blackhole(info);
    let classes = [A4_WEB, A4_VIDEO, A4_CALLS, A4_TRADING];
    let quarters = [0x0000, 0x4000, 0x8000];
    let hits = classes
        .iter()
        .flat_map(|&d| quarters.map(move |q| (d, q)))
        .filter(|&(d, q)| {
            let key = crate::cache_gate::key(0x0a00_0001 | src << 16 | q, 0x0a00_0101 | dst << 16) | d as u64;
            entries.iter().any(|e| e.key == key && matches!(e.action, TableAction::Drop))
        })
        .count();
    assert!(hits == 0 || hits == 12, "AS{src} to AS{dst}: every class and sender quarter, or none ({hits})");
    hits == 12
}

#[test]
fn a_per_mb_buyer_s_traffic_is_blackholed_unless_it_leaves_through_a_customer() {
    let w1 = w1();
    assert!(dropped(&w1, 6, 7), "to a peer");
    assert!(dropped(&w1, 6, 27), "to a provider");
    assert!(dropped(&w1, 6, 12), "no route: the Tier-1");
    assert!(!dropped(&w1, 6, 23), "to an on-time customer");
    assert!(!dropped(&w1, 6, 30), "to a customer's customer");
    assert!(!dropped(&w1, 6, 8), "to another signed buyer, whatever its label");
    assert!(!dropped(&w1, 6, 5), "into our own AS");
}

#[test]
fn on_time_buyers_and_plain_peers_are_not_blackholed() {
    let w1 = w1();
    for src in [23, 25, 28, 1, 4, 7] {
        assert!(!dropped(&w1, src, 7), "AS{src}");
    }
}

#[test]
fn every_world_s_per_mb_buyers_are_blackholed_on_its_seat() {
    let peer = |d| route(d, vec![d], A4_PEER);
    let w2 = seat(29, vec![peer(25), peer(31), route(26, vec![26], A4_CUSTOMER), peer(30)]);
    assert!(dropped(&w2, 25, 30), "W2 GPT 2, #894");
    assert!(dropped(&w2, 31, 30), "W2 Burst Lanterns, #1616");
    assert!(!dropped(&w2, 26, 30), "W2 Rapid Otters bills on-time Mb");
    assert!(!dropped(&w2, 25, 26), "to an on-time customer");
    let w4 = seat(13, vec![peer(9), peer(19), peer(14)]);
    assert!(dropped(&w4, 9, 14), "W4 GPT 2, #897");
    assert!(dropped(&w4, 19, 14), "W4 123455, #509");
}

#[test]
fn the_shipped_build_includes_the_blackhole_on_every_seat() {
    assert!(through::on("blackhole"));
    let w4 = seat(13, vec![route(9, vec![9], A4_PEER), route(14, vec![14], A4_PEER)]);
    assert!(!through::entries(&w4).is_empty(), "W3/W4 seat, not just World 1");
}
