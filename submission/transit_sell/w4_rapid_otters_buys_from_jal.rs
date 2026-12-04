//! World 4: Rapid Otters (party 0) buys transit from JalebiStreet (party 1).
//! Rapid Otters pays `price` per Mb crossing between them, either way, every
//! class. No refund. Terms from Rapid Otters' chat offer (Mon Nov 16 21:57).
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let bytes = up.bytes.saturating_add(down.bytes);
    let mut out = input.out();
    out.pay(0, 1, wire::per_mb(input.term("price"), bytes));
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 4,
    parties: ["Rapid Otters", "JalebiStreet"],
    links: [("Rapid Otters", "JalebiStreet", "transit")],
    cap: 300,
    rounds: 3,
    terms: [("price", "$/Mb", 0.50)],
    reads: [
        "Rapid Otters buys transit from JalebiStreet.",
        "Rapid Otters pays JalebiStreet $0.50 for every Mb that crosses between them, either way.",
        "At most $300 a round. 3 rounds, then renews unless either side declines.",
    ],
}
