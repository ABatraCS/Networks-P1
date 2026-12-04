//! Joint bid on the World 3 shared cache, 50 cr per party, for our east IXP (4).
//!
//! JalebiStreet (party 0) owns the cache and installs it at IXP 4; it serves jknetwork and spatulameow there.
//! No payments between the parties after the auction, and no traffic links.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "jknetwork", "spatulameow"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "shared_cache", 150),
        ("share_1", "cr", 50),
        ("share_2", "cr", 50),
        ("share_3", "cr", 50),
    ],
    reads: [
        "A joint bid of 150 cr on the shared cache: JalebiStreet 50, jknetwork 50, spatulameow 50.",
        "JalebiStreet owns the cache and will install it at IXP 4 (its east IXP), where it serves jknetwork and spatulameow.",
    ],
}
