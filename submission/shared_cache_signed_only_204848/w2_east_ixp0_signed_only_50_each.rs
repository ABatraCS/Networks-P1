//! Shared-cache fallback excluding unsigned partners from file #999.
//! Signature snapshot: 2026-11-19T02:48:48Z. All replacement parties must sign again.
//! 50 credits each; zero ongoing settlement payments.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "spatulameow", "bevo_baddies"],
    links: [],
    cap: 0,
    rounds: 3,
    terms: [
        ("bid", "shared_cache", 150),
        ("share_1", "cr", 50),
        ("share_2", "cr", 50),
        ("share_3", "cr", 50),
    ],
    reads: [
        "A joint bid of 150 cr on the shared cache: JalebiStreet 50, spatulameow 50, bevo_baddies 50.",
        "JalebiStreet owns the cache and will install it at IXP 0 (its east IXP), where it serves spatulameow and bevo_baddies.",
    ],
}
