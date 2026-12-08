//! W2: network buys transit from JalebiStreet, including routes JalebiStreet
//! buys across the ring. $0.85 per Mb that crosses, either way, above 80 Mb
//! free a round; cap $1,000 a round; 2 rounds at a time, renewing.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    // free_mb is in millionths of a Mb; one Mb is 125,000 bytes.
    let free = input.term("free_mb") as u64 / 8;
    let owed = wire::per_mb(input.term("price"), (up.bytes + down.bytes).saturating_sub(free));
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["network", "JalebiStreet"],
    links: [("network", "JalebiStreet", "transit")],
    cap: 1000,
    rounds: 2,
    terms: [("price", "$/Mb", 0.85), ("free_mb", "Mb", 80)],
    reads: [
        "network buys transit from JalebiStreet in World 2. Going by Round 7 routes, this one agreement reaches 29 of the 30 other networks. Routes can change between rounds.",
        "The first 80 Mb a round are free. Above that, network pays JalebiStreet $0.85 for every Mb that crosses between them, in either direction.",
        "The Tier-1 charges $1.50 per Mb, so every Mb network moves here from the Tier-1 costs at least $0.65 less.",
        "No fixed fee or minimum: in a round with 80 Mb or less, network pays nothing.",
        "No refund: late and lost traffic is billed like any other.",
        "2 rounds, then renews unless either side declines.",
        "Rounds 6 and 7 carried under 80 Mb on peering alone, so they show $0. The bill grows with what network sends and receives through JalebiStreet.",
    ],
}
