//! World 4: JalebiStreet (party 0) buys full transit from Bmobile (party 1) for Round 9.
//! [user, 2026-12-09] $0.50 per Mb crossing between us, either direction, that arrives on time
//! end to end (late and lost free). Refund: [user] $0.50 back for every Mb JalebiStreet hands to
//! Bmobile that arrives late or is lost; below $0 the seller pays JalebiStreet the difference.
//! Cap $300 either way. No fixed fee. 1 round. [claude] built.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> Bmobile
    let theirs = input.sum(1, 0, |_| true); // Bmobile -> JalebiStreet
    let mut owed = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    // Refund: $0.50 back for every Mb JalebiStreet handed the seller that was late or lost.
    owed -= wire::per_mb(input.term("refund"), ours.late.saturating_add(ours.lost));
    let owed = owed.clamp(-300_000_000, 300_000_000); // cap $300 either way
    let mut out = input.out();
    if owed != 0 {
        out.pay(0, 1, owed); // positive: JalebiStreet pays Bmobile; negative: Bmobile pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 4,
    parties: ["JalebiStreet", "Bmobile"],
    links: [("JalebiStreet", "Bmobile", "transit")],
    cap: 300,
    rounds: 1,
    terms: [
        ("price", "$/Mb on time", 0.50),
        ("refund", "$/Mb late or lost", 0.50),
    ],
    reads: [
        "JalebiStreet buys FULL transit from Bmobile in World 4: Bmobile gives JalebiStreet its full table, incl. routes from its peers and providers, and carries that traffic.",
        "JalebiStreet pays Bmobile $0.50 per Mb crossing between them, either direction, that arrives ON TIME end to end. Late and lost Mb are free. No fixed fee.",
        "Refund: Bmobile pays back $0.50 for every Mb JalebiStreet hands to Bmobile (that direction only) that arrives late or is lost.",
        "The round's payment is the bill minus that refund; if negative, Bmobile pays JalebiStreet the difference.",
        "Payments are capped at $300 a round, whichever side pays.",
        "One round from the next cutoff (Round 9, the last round).",
    ],
}
