//! World 2: JalebiStreet discounts Burst Lanterns' #1616 transit bill by $72 a round, $144 over
//! Rounds 8 and 9, for the Round 6 duplicate cache fee (#1615 billed beside #1616). Counter to
//! their #2017 (all $144 at once). [user, 2026-12-07 21:35 CT] 1-round term that renews.
//! The discount is at most that round's #1616 fee ($0.85/Mb crossing either way above 160 Mb),
//! computed from the readings between us.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let a = input.sum(0, 1, |_| true);
    let b = input.sum(1, 0, |_| true);
    let bytes = a.bytes.saturating_add(b.bytes);
    let free = input.term("free_mb") as u64 / 8; // millionths of a Mb -> bytes (1 Mb = 125_000 B)
    let fee_1616 = wire::per_mb(input.term("price_1616"), bytes.saturating_sub(free));
    let discount = input.term("discount_per_round").min(fee_1616);
    let mut out = input.out();
    if discount > 0 {
        out.pay(0, 1, discount); // JalebiStreet pays Burst Lanterns back
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "Burst Lanterns"],
    links: [],
    cap: 72,
    rounds: 1,
    terms: [
        ("discount_per_round", "$", 72.00),
        ("price_1616", "$/Mb", 0.85),
        ("free_mb", "Mb", 160.0),
    ],
    reads: [
        "For the Round 6 duplicate cache fee under #1615, JalebiStreet gives Burst Lanterns a $144 discount on its #1616 transit bill, as $72 x 2 (Rounds 8 and 9) to spread the cost on our leaderboard score.",
        "Each round JalebiStreet pays back $72 of that round's #1616 fee, or the whole fee if it is less.",
        "It adds no links and charges Burst Lanterns nothing. #1616 and all other agreements are unchanged.",
        "This is an alternative to #2017, not in addition to it.",
    ],
}
