//! Shared-cache fallback excluding unsigned partners from file #998.
//! Signature snapshot: 2026-11-19T02:48:48Z. All replacement parties must sign again.
//! 50 credits each; zero ongoing settlement payments.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "bevo_baddies"],
    links: [],
    cap: 0,
    rounds: 3,
    terms: [
        ("bid", "shared_cache", 100),
        ("share_1", "cr", 50),
        ("share_2", "cr", 50),
    ],
    reads: [
        "A joint bid of 100 cr on the shared cache: JalebiStreet 50, bevo_baddies 50.",
        "JalebiStreet owns the cache and will install it at IXP 7 (its west IXP), where it serves bevo_baddies.",
    ],
}
