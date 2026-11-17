//! Exercise the actual World 1 offer WASM, including its embedded terms.
#![cfg(feature = "wasm")]

use competitive_net_sim::a4::{
    deal::Deal,
    settle::{self, SettleLimits},
};
use switch_program_types::{ReadingW, SettleInput2W};

fn module() -> Vec<u8> {
    std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),
        "/examples/agreements/badgers_w1/target/wasm32-unknown-unknown/release/agreement_badgers_w1.wasm"))
        .expect("build examples/agreements/badgers_w1 first")
}

fn input(readings: Vec<ReadingW>) -> SettleInput2W {
    let d = Deal::read(&module()).unwrap();
    d.agreement(&[2, 5]).input(5000, 10000, readings, vec![])
}

fn pay(i: &SettleInput2W) -> Vec<f64> {
    let m = module();
    let d = Deal::read(&m).unwrap();
    let (pay, state) = settle::settle(&m, i, &[d.cap as f64; 2], &SettleLimits::default()).unwrap();
    assert_eq!(state, i.state);
    assert_eq!(pay[0] + pay[1], 0.0);
    pay
}

#[test]
fn embedded_deal_matches_offer_and_has_no_imports() {
    let m = module();
    assert!(m.len() <= 1_048_576);
    let d = Deal::read(&m).unwrap();
    assert_eq!(d.world, 1);
    assert_eq!(d.parties, ["Anycast Badgers", "JalebiStreet"]);
    assert_eq!(
        d.links,
        [(
            "Anycast Badgers".into(),
            "JalebiStreet".into(),
            "transit".into()
        )]
    );
    assert_eq!((d.cap, d.rounds), (900, 3));
    assert_eq!(
        d.terms,
        [("price".into(), "$/Mb".into(), "1.25".into(), 1_250_000)]
    );
    assert_eq!(settle::abi(&m).unwrap(), 2);
    let module = wasmtime::Module::new(&wasmtime::Engine::default(), &m).unwrap();
    assert_eq!(module.imports().count(), 0);
}

#[test]
fn both_directions_charge_crossed_bytes_without_recounting_outcomes() {
    let mut i = input(vec![
        ReadingW {
            from: 2,
            to: 5,
            bytes: 1_250_000,
            on_time: 250_000,
            late: 500_000,
            lost: 500_000,
            returned: 125_000,
            class: 1,
            ..Default::default()
        },
        ReadingW {
            from: 5,
            to: 2,
            bytes: 625_000,
            on_time: 625_000,
            epoch: 1,
            class: 4,
            ..Default::default()
        },
        ReadingW {
            from: 1,
            to: 5,
            bytes: 125_000_000,
            ..Default::default()
        },
    ]);
    i.state = vec![42];
    assert_eq!(pay(&i), [18.75, -18.75]); // 15 Mb at $1.25, party 0 pays.
    i.rounds_run = 8;
    assert_eq!(pay(&i), [18.75, -18.75]);
}

#[test]
fn no_traffic_never_pays_even_with_history() {
    let mut i = input(vec![]);
    i.rounds_run = 8;
    i.state = vec![255; 4096];
    assert_eq!(pay(&i), [0.0, 0.0]);
}

#[test]
fn cap_boundary_and_extreme_counts_never_reverse_payment() {
    for (bytes, expected) in [
        (89_999_999, 899.99999),
        (90_000_000, 900.0),
        (90_000_001, 900.0),
        (u64::MAX, 900.0),
    ] {
        let i = input(vec![ReadingW {
            from: 2,
            to: 5,
            bytes,
            ..Default::default()
        }]);
        assert_eq!(pay(&i), [expected, -expected]);
    }
    let i = input(vec![
        ReadingW {
            from: 2,
            to: 5,
            bytes: u64::MAX,
            ..Default::default()
        },
        ReadingW {
            from: 5,
            to: 2,
            bytes: u64::MAX,
            ..Default::default()
        },
    ]);
    assert_eq!(pay(&i), [900.0, -900.0]);
}
