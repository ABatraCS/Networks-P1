//! World 3: JalebiStreet (party 0) buys full transit from Network Champions (party 1) for Round 9.
//! [user, 2026-12-09] $0.50 per Mb crossing between us, either direction, that arrives on time
//! end to end (late and lost free). Refund: in a round where under 90% of the traffic
//! JalebiStreet hands to Network Champions arrives on time, $50 comes off the bill; below $0 the seller pays
//! JalebiStreet the difference. Cap $300 either way. No fixed fee. 1 round. [claude] built.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let ours = input.sum(0, 1, |_| true); // JalebiStreet -> Network Champions
    let theirs = input.sum(1, 0, |_| true); // Network Champions -> JalebiStreet
    let mut owed = wire::per_mb(input.term("price"), ours.on_time.saturating_add(theirs.on_time));
    // Refund when less than 90% of what JalebiStreet handed Network Champions arrived on time.
    if ours.bytes > 0
        && (ours.on_time as i128) * 1_000_000 < input.term("min_on_time") as i128 * ours.bytes as i128
    {
        owed -= input.term("refund");
    }
    let owed = owed.clamp(-300_000_000, 300_000_000); // cap $300 either way
    let mut out = input.out();
    if owed != 0 {
        out.pay(0, 1, owed); // positive: JalebiStreet pays Network Champions; negative: Network Champions pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "Network Champions"],
    links: [("JalebiStreet", "Network Champions", "transit")],
    cap: 300,
    rounds: 1,
    terms: [
        ("price", "$/Mb on time", 0.50),
        ("min_on_time", "fraction", 0.90),
        ("refund", "$", 50.00),
    ],
    reads: [
        "JalebiStreet buys FULL transit from Network Champions in World 3: Network Champions gives JalebiStreet its full table, incl. routes from its peers and providers, and carries that traffic.",
        "JalebiStreet pays Network Champions $0.50 per Mb crossing between them, either direction, that arrives ON TIME end to end. Late and lost Mb are free. No fixed fee.",
        "Refund: in a round where under 90% of the traffic JalebiStreet hands to Network Champions (that direction only) arrives on time, Network Champions pays back $50.",
        "The round's payment is the bill minus that $50; if negative, Network Champions pays JalebiStreet the difference.",
        "Payments are capped at $300 a round, whichever side pays.",
        "One round from the next cutoff (Round 9, the last round).",
    ],
}
