//! World 2: JalebiStreet (party 0) buys transit from 123455 (party 1), replacing #434.
//! Same price ($0.85 per Mb, either direction) and cap ($800) as #434, but only Mb that
//! arrive on time end to end are billed; late and lost Mb are free, so #434's $10
//! refund below 70% on time is dropped. 1 round. [claude, 2026-12-09]
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> 123455
    let theirs = input.sum(1, 0, |_| true); // 123455 -> JalebiStreet
    let bill = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    let mut out = input.out();
    if bill > 0 {
        out.pay(0, 1, bill.min(800_000_000)); // JalebiStreet pays 123455, at most $800
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "123455"],
    links: [("JalebiStreet", "123455", "transit")],
    cap: 800,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.85)],
    reads: [
        "JalebiStreet buys transit from 123455 in World 2. Same price and cap as No. 434: $0.85 per Mb crossing between them in either direction, at most $800 a round.",
        "The one change from No. 434: only Mb that arrive ON TIME end to end are billed. Late or lost Mb cost nothing, so No. 434's $10 refund below 70% on time is dropped.",
        "No fixed fee, no refund, no minimum.",
        "This replaces No. 434, it is not an extra bill: once both have signed this file, JalebiStreet declines No. 434's renewal, so only this file bills in Round 9.",
        "One round from the next cutoff, then renews one round at a time unless either side declines.",
    ],
}
