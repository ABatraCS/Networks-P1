//! World 2: JalebiStreet credits Burst Lanterns $144 for the Round 6 duplicate cache fee
//! (#1615 billed beside #1616), as $72 a round. Counter to their #2017 (all $144 at once).
//! [user, 2026-12-07 21:35 CT] 1-round term that renews; flat $72 each round it runs.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    out.pay(0, 1, input.term("credit_per_round")); // JalebiStreet pays Burst Lanterns
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "Burst Lanterns"],
    links: [],
    cap: 72,
    rounds: 1,
    terms: [("credit_per_round", "$", 72.00)],
    reads: [
        "JalebiStreet credits Burst Lanterns $144 for the Round 6 duplicate cache fee under #1615, paid as $72 x 2 (Rounds 8 and 9) to spread the cost on our leaderboard score.",
        "It adds no links and charges Burst Lanterns nothing. #1616 and all other agreements are unchanged.",
        "This is an alternative to #2017, not in addition to it.",
    ],
}
