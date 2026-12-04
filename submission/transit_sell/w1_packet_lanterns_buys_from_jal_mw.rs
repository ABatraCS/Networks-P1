//! W1: Packet Lanterns buys transit from JalebiStreet over JalebiStreet's microwave link.
//! $0.70 per on-time Mb either way; late or
//! lost Mb are free; cap $250 a round; 1 round, renewing.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let owed = wire::per_mb(input.term("price"), up.on_time + down.on_time);
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["Packet Lanterns", "JalebiStreet"],
    links: [("Packet Lanterns", "JalebiStreet", "transit")],
    cap: 250,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.70)],
    reads: [
        "Packet Lanterns buys transit from JalebiStreet over JalebiStreet's World 1 microwave link across the ring.",
        "Packet Lanterns pays JalebiStreet $0.70 for every Mb crossing between them, in either direction, that arrives on time end to end. Late or lost traffic costs nothing.",
        "At most $250 a round. 1 round, then renews unless either side declines.",
    ],
}
