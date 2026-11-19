//! Joint bid on the World 1 shared cache, 25 cr per party, for our west IXP (1).
//!
//! JalebiStreet (party 0) owns the cache and installs it at IXP 1; it serves 123455 and Bmobile there.
//! No payments between the parties after the auction, and no traffic links.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // no payments
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "123455", "Bmobile"],
    links: [],
    cap: 0,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "shared_cache", 75),
        ("share_1", "cr", 25),
        ("share_2", "cr", 25),
        ("share_3", "cr", 25),
    ],
    reads: [
        "A joint bid of 75 cr on the shared cache: JalebiStreet 25, 123455 25, Bmobile 25.",
        "JalebiStreet owns the cache and will install it at IXP 1 (its west IXP), where it serves 123455 and Bmobile.",
        "No payments between the parties after the auction, in any round.",
    ],
}
