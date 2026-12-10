//! World 2: JalebiStreet (party 0) buys transit from RedBull (party 1), replacing #498.
//! Same price ($0.85 per Mb, either direction) and cap ($300) as #498, but only Mb that
//! arrive on time end to end are billed; late and lost Mb are free. 1 round. [claude, 2026-12-09]
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> RedBull
    let theirs = input.sum(1, 0, |_| true); // RedBull -> JalebiStreet
    let bill = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    let mut out = input.out();
    if bill > 0 {
        out.pay(0, 1, bill.min(300_000_000)); // JalebiStreet pays RedBull, at most $300
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "RedBull"],
    links: [("JalebiStreet", "RedBull", "transit")],
    cap: 300,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.85)],
    reads: [
        "JalebiStreet buys transit from RedBull in World 2. Same price and cap as No. 498: $0.85 per Mb crossing between them in either direction, at most $300 a round.",
        "The one change from No. 498: only Mb that arrive ON TIME end to end are billed. Late or lost Mb cost nothing.",
        "No fixed fee, no refund, no minimum.",
        "This replaces No. 498, it is not an extra bill: once both have signed this file, JalebiStreet declines No. 498's renewal, so only this file bills in Round 9.",
        "One round from the next cutoff, then renews one round at a time unless either side declines.",
    ],
}
