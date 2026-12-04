//! Auction 3 joint bid on the World 1 microwave link across the ring.
//! JalebiStreet (party 0) owns the link; Packet Lanterns pays a share. No payments after the auction.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "Packet Lanterns"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "cross_ring.microwave", 434),
        ("share_1", "cr", 234),
        ("share_2", "cr", 200),
    ],
    reads: [
        "A joint bid of 434 cr on the microwave link across the ring: JalebiStreet 234, Packet Lanterns 200.",
        "JalebiStreet owns the link (50 Mb/s, 12 ms) and installs it from one of its hubs to IXP 5 or IXP 6; Packet Lanterns has a hub at both.",
        "Nobody pays anybody after the auction.",
    ],
}
