//! Auction 3 joint bid on the World 4 microwave link across the ring.
//! JalebiStreet (party 0) owns the link; spatulameow pays a share. No payments after the auction.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 4,
    parties: ["JalebiStreet", "spatulameow"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "cross_ring.microwave", 454),
        ("share_1", "cr", 254),
        ("share_2", "cr", 200),
    ],
    reads: [
        "A joint bid of 454 cr on the microwave link across the ring: JalebiStreet 254, spatulameow 200.",
        "JalebiStreet owns the link (50 Mb/s, 12 ms) and installs it from its hub at IXP 4 to IXP 0, where spatulameow has a hub.",
        "Nobody pays anybody after the auction.",
    ],
}
