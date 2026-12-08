//! W1: Packet Lanterns buys transit from JalebiStreet over JalebiStreet's microwave link.
//! $0.75 per Mb that crosses, either way; cap $300 a round; 2 rounds
//! at a time, renewing.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let owed = wire::per_mb(input.term("price"), up.bytes + down.bytes);
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["Packet Lanterns", "JalebiStreet"],
    links: [("Packet Lanterns", "JalebiStreet", "transit")],
    cap: 300,
    rounds: 2,
    terms: [("price", "$/Mb", 0.75)],
    reads: [
        "Packet Lanterns buys transit from JalebiStreet in World 1, over JalebiStreet's microwave link across the ring (IXP 6 to IXP 2).",
        "Packet Lanterns pays JalebiStreet $0.75 for every Mb that crosses between them, in either direction.",
        "At most $300 a round. No fixed fee or minimum. 2 rounds, then renews unless either side declines.",
    ],
}
