//! Auction 3 joint bid on the World 3 microwave link across the ring.
//! JalebiStreet (party 0) owns the link; Stray Lanterns pays a share. No payments after the auction.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "Stray Lanterns"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "cross_ring.microwave", 462),
        ("share_1", "cr", 262),
        ("share_2", "cr", 200),
    ],
    reads: [
        "A joint bid of 462 cr on the microwave link across the ring: JalebiStreet 262, Stray Lanterns 200.",
        "JalebiStreet owns the link (50 Mb/s, 12 ms) and installs it from one of its hubs to IXP 7 or IXP 0; Stray Lanterns has a hub at both.",
        "Nobody pays anybody after the auction.",
    ],
}
