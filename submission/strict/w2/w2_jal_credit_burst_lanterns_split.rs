//! World 2: JalebiStreet credits Burst Lanterns $144 for the Round 6 duplicate cache fee
//! (#1615 billed beside #1616), split $72 a round over Rounds 8 and 9. Counter to their #2017
//! (all $144 at once). [user, 2026-12-07 21:20 CT]
//! Each round's credit is at most that round's #1616 fee ($0.85/Mb crossing either way above
//! 160 Mb), so no #1616 traffic means no credit that round.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let a = input.sum(0, 1, |_| true);
    let b = input.sum(1, 0, |_| true);
    let bytes = a.bytes.saturating_add(b.bytes);
    let free = input.term("free_mb") as u64 / 8; // free Mb in millionths -> bytes (Mb = 125_000 B)
    let fee_1616 = wire::per_mb(input.term("price_1616"), bytes.saturating_sub(free));
    let credit = input.term("credit_per_round").min(fee_1616);
    let mut out = input.out();
    if credit > 0 {
        out.pay(0, 1, credit); // JalebiStreet pays Burst Lanterns
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "Burst Lanterns"],
    links: [],
    cap: 72,
    rounds: 2,
    terms: [
        ("credit_per_round", "$", 72.00),
        ("price_1616", "$/Mb", 0.85),
        ("free_mb", "Mb", 160.0),
    ],
    reads: [
        "JalebiStreet credits Burst Lanterns $144 in total for the Round 6 duplicate cache fee under #1615, paid as $72 in each of Rounds 8 and 9.",
        "Each round's credit is at most that round's #1616 full-transit fee ($0.85 per Mb crossing either way above 160 Mb): no #1616 traffic, no credit that round.",
        "It adds no links and charges Burst Lanterns nothing. #1616 and all other agreements are unchanged.",
        "This is an alternative to #2017, not in addition to it. Two rounds from the next cutoff.",
    ],
}
