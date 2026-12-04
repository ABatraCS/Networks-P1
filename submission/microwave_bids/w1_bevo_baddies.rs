//! Auction 3 joint bid on the World 1 microwave link across the ring.
//! JalebiStreet (party 0) owns the link; bevo_baddies pays a share. No payments after the auction.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "bevo_baddies"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "cross_ring.microwave", 434),
        ("share_1", "cr", 234),
        ("share_2", "cr", 200),
    ],
    reads: [
        "A joint bid of 434 cr on the microwave link across the ring: JalebiStreet 234, bevo_baddies 200.",
        "JalebiStreet owns the link (50 Mb/s, 12 ms) and installs it from its hub at IXP 2 to IXP 6, where bevo_baddies has a hub.",
        "Nobody pays anybody after the auction.",
    ],
}
