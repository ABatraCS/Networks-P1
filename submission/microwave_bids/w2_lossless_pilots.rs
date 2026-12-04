//! Auction 3 joint bid on the World 2 microwave link across the ring.
//! JalebiStreet (party 0) owns the link; Lossless Pilots pays a share. No payments after the auction.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "Lossless Pilots"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "cross_ring.microwave", 445),
        ("share_1", "cr", 245),
        ("share_2", "cr", 200),
    ],
    reads: [
        "A joint bid of 445 cr on the microwave link across the ring: JalebiStreet 245, Lossless Pilots 200.",
        "JalebiStreet owns the link (50 Mb/s, 12 ms) and installs it from its hub at IXP 0 to IXP 4, where Lossless Pilots has a hub.",
        "Nobody pays anybody after the auction.",
    ],
}
