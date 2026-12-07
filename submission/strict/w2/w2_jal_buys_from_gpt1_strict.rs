//! World 2: JalebiStreet (party 0) buys transit from GPT 1 (party 1), replacing #1273
//! ($0.65 per on-time Mb, cap $200), with a delivery penalty. [user, 2026-12-07]
//!
//! Bill: $0.50 per Mb that crosses between us, either way, and arrives on time end to end.
//! Penalty: $1.00 per Mb of JalebiStreet's traffic handed to GPT 1 that arrives late or is
//! lost (our homes earn $1/Mb on Web and Video: `classes[].home_price_per_mb`). Net = bill −
//! penalty: JalebiStreet pays GPT 1 if positive, GPT 1 pays JalebiStreet if negative. Cap $150.
//! R7 readings: we handed GPT 1 246 Mb, 48% on time (border report: 45% lost inside GPT 1).
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> GPT 1
    let theirs = input.sum(1, 0, |_| true); // GPT 1 -> JalebiStreet
    let bill = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    let penalty = wire::per_mb(input.term("penalty"), ours.late.saturating_add(ours.lost));
    let net = bill - penalty;
    let cap = 150_000_000;
    let mut out = input.out();
    if net > 0 {
        out.pay(0, 1, net.min(cap)); // JalebiStreet pays GPT 1
    } else if net < 0 {
        out.pay(1, 0, (-net).min(cap)); // GPT 1 pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "GPT 1"],
    links: [("JalebiStreet", "GPT 1", "transit")],
    cap: 150,
    rounds: 1,
    terms: [
        ("price", "$/Mb", 0.50),
        ("penalty", "$/Mb", 1.00),
    ],
    reads: [
        "JalebiStreet buys transit from GPT 1 in World 2.",
        "JalebiStreet pays GPT 1 $0.50 per Mb that crosses between them, in either direction, and arrives on time end to end.",
        "GPT 1 pays JalebiStreet $1.00 per Mb of JalebiStreet's traffic handed to GPT 1 that arrives late or is lost. The two are netted: whoever owes more pays the difference.",
        "Payments are capped at $150 per round. No fixed fee or allowance.",
        "The agreement runs for one round, then renews one round at a time unless either party declines renewal.",
    ],
}
