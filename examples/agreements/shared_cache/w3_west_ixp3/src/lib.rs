//! Joint bid on the World 3 shared cache, 25 cr per party, for our west IXP (3).
//!
//! JalebiStreet (party 0) owns the cache and installs it at IXP 3; it serves jknetwork there.
//! No payments between the parties after the auction, and no traffic links.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "jknetwork"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "shared_cache", 50),
        ("share_1", "cr", 25),
        ("share_2", "cr", 25),
    ],
    reads: [
        "A joint bid of 50 cr on the shared cache: JalebiStreet 25, jknetwork 25.",
        "JalebiStreet owns the cache and will install it at IXP 3 (its west IXP), where it serves jknetwork.",
        "No payments between the parties after the auction, in any round.",
    ],
}
