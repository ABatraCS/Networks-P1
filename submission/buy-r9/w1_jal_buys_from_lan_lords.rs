//! World 1: JalebiStreet (party 0) buys full transit from LAN Lords (party 1) for Round 9.
//! [user, 2026-12-09] $0.50 per Mb crossing between us, either direction, that arrives on time
//! end to end (late and lost free). Refund: [user] $0.50 back for every Mb JalebiStreet hands to
//! LAN Lords that arrives late or is lost; below $0 the seller pays JalebiStreet the difference.
//! Cap $300 either way. No fixed fee. 1 round. [claude] built.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> LAN Lords
    let theirs = input.sum(1, 0, |_| true); // LAN Lords -> JalebiStreet
    let mut owed = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    // Refund: $0.50 back for every Mb JalebiStreet handed the seller that was late or lost.
    owed -= wire::per_mb(input.term("refund"), ours.late.saturating_add(ours.lost));
    let owed = owed.clamp(-300_000_000, 300_000_000); // cap $300 either way
    let mut out = input.out();
    if owed != 0 {
        out.pay(0, 1, owed); // positive: JalebiStreet pays LAN Lords; negative: LAN Lords pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "LAN Lords"],
    links: [("JalebiStreet", "LAN Lords", "transit")],
    cap: 300,
    rounds: 1,
    terms: [
        ("price", "$/Mb on time", 0.50),
        ("refund", "$/Mb late or lost", 0.50),
    ],
    reads: [
        "JalebiStreet buys transit from LAN Lords.",
        "JalebiStreet pays LAN Lords $0.50 for every Mb that crosses between them, either way, and arrives on time. Late or lost Mb are free.",
        "LAN Lords pays back $0.50 for every Mb from JalebiStreet that is late or lost. If that is more than the bill, LAN Lords pays the difference.",
        "At most $300 in a round. No fixed fee.",
        "Runs 1 round.",
    ],
}
