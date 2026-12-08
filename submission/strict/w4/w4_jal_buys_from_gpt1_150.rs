//! World 4: JalebiStreet (party 0) buys transit from GPT 1 (party 1), replacing #1573
//! ($0.50 per on-time Mb, cap $250) on the terms GPT 1 itself offered in World 2 (#2014):
//! $0.50 per on-time Mb either way, cap $150, late and lost free. [user, 2026-12-07 21:10 CT]
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> GPT 1
    let theirs = input.sum(1, 0, |_| true); // GPT 1 -> JalebiStreet
    let bill = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    let mut out = input.out();
    if bill > 0 {
        out.pay(0, 1, bill.min(150_000_000)); // JalebiStreet pays GPT 1
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 4,
    parties: ["JalebiStreet", "GPT 1"],
    links: [("JalebiStreet", "GPT 1", "transit")],
    cap: 150,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.50)],
    reads: [
        "JalebiStreet buys transit from GPT 1 in World 4, on the same terms GPT 1 offered in World 2 (No. 2014): $0.50 per Mb ON TIME in either direction, $150 per-round cap.",
        "Late and lost traffic costs nothing. No delivery penalty, refund or fixed fee.",
        "This replaces No. 1573 ($0.50, cap $250): it is an alternative, not an additional invoice. JalebiStreet declines renewal of No. 1573 once both have signed this one.",
        "One round from the next cutoff, then renews one round at a time unless either party declines renewal.",
    ],
}
