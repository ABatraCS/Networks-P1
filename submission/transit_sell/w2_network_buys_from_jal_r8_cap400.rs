//! W2: network buys transit from JalebiStreet, including routes JalebiStreet
//! buys across the ring. $0.85 per Mb that crosses, either way, above 80 Mb
//! free a round; cap $400 a round; 2 rounds at a time, renewing.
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
    cap: 400,
    rounds: 2,
    terms: [("price", "$/Mb", 0.85), ("free_mb", "Mb", 80)],
    reads: [
        "network buys transit from JalebiStreet in World 2. Going by Round 7 routes, this one agreement reaches 29 of the 30 other networks. Routes can change between rounds.",
        "The first 80 Mb a round are free. Above that, network pays JalebiStreet $0.85 for every Mb that crosses between them, in either direction.",
        "That is 43% below the Tier-1 price of $1.50 per Mb. With the free 80 Mb, 550 Mb in a round costs $399.50 here and $825 on the Tier-1.",
        "At most $400 a round: everything past about 551 Mb is free. No fixed fee or minimum.",
    ],
}
