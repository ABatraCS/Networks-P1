//! Joint bid on the World 1 shared cache, 50 cr per party, for our west IXP (1).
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
        ("bid", "shared_cache", 150),
        ("share_1", "cr", 50),
        ("share_2", "cr", 50),
        ("share_3", "cr", 50),
    ],
    reads: [
        "A joint bid of 150 cr on the shared cache: JalebiStreet 50, 123455 50, Bmobile 50.",
        "JalebiStreet owns the cache and will install it at IXP 1 (its west IXP), where it serves 123455 and Bmobile.",
    ],
}
