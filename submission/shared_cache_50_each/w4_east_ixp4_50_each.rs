//! Joint bid on the World 4 shared cache, 50 cr per party, for our east IXP (4).
//!
//! JalebiStreet (party 0) owns the cache and installs it at IXP 4; it serves 123455 there.
//! No payments between the parties after the auction, and no traffic links.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 4,
    parties: ["JalebiStreet", "123455"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "shared_cache", 100),
        ("share_1", "cr", 50),
        ("share_2", "cr", 50),
    ],
    reads: [
        "A joint bid of 100 cr on the shared cache: JalebiStreet 50, 123455 50.",
        "JalebiStreet owns the cache and will install it at IXP 4 (its east IXP), where it serves 123455.",
    ],
}
