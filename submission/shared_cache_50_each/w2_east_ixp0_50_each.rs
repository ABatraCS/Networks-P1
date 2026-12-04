//! Joint bid on the World 2 shared cache, 50 cr per party, for our east IXP (0).
//!
//! JalebiStreet (party 0) owns the cache and installs it at IXP 0; it serves Burst Lanterns, spatulameow and bevo_baddies there.
//! No payments between the parties after the auction, and no traffic links.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "Burst Lanterns", "spatulameow", "bevo_baddies"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "shared_cache", 200),
        ("share_1", "cr", 50),
        ("share_2", "cr", 50),
        ("share_3", "cr", 50),
        ("share_4", "cr", 50),
    ],
    reads: [
        "A joint bid of 200 cr on the shared cache: JalebiStreet 50, Burst Lanterns 50, spatulameow 50, bevo_baddies 50.",
        "JalebiStreet owns the cache and will install it at IXP 0 (its east IXP), where it serves Burst Lanterns, spatulameow and bevo_baddies.",
    ],
}
