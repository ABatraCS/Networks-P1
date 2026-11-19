//! Joint bid on the World 2 shared cache, 25 cr per party, for our east IXP (0).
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
        ("bid", "shared_cache", 100),
        ("share_1", "cr", 25),
        ("share_2", "cr", 25),
        ("share_3", "cr", 25),
        ("share_4", "cr", 25),
    ],
    reads: [
        "A joint bid of 100 cr on the shared cache: JalebiStreet 25, Burst Lanterns 25, spatulameow 25, bevo_baddies 25.",
        "JalebiStreet owns the cache and will install it at IXP 0 (its east IXP), where it serves Burst Lanterns, spatulameow and bevo_baddies.",
    ],
}
