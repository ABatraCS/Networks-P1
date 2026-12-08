//! World 3: JalebiStreet (party 0) buys transit from 123455 (party 1), replacing #1544.
//! Same price, free allowance, cap and term as #1544; only Mb that arrive on time count.
//! $0.85 per on-time Mb either way above 100 on-time Mb a round; cap $800; 1 round, renewing.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let on_time = input.sum(0, 1, |_| true).on_time.saturating_add(input.sum(1, 0, |_| true).on_time);
    let free = (input.term("free_mb") / 8) as u64; // millionths of a Mb are bits
    let mut out = input.out();
    out.pay(0, 1, wire::per_mb(input.term("price"), on_time.saturating_sub(free)));
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "123455"],
    links: [("JalebiStreet", "123455", "transit")],
    cap: 800,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.85), ("free_mb", "Mb on time", 100)],
    reads: [
        "JalebiStreet buys transit from 123455 in World 3. Same price, free allowance, cap and term as #1544, but only traffic that arrives on time counts.",
        "The first 100 Mb a round that cross between them, either way, and arrive on time end to end are free.",
        "Above that, JalebiStreet pays 123455 $0.85 for every Mb that crosses, either way, and arrives on time. Late or lost traffic costs nothing.",
        "At most $800 a round. Runs one round, then renews unless either side declines.",
        "This replaces #1544: JalebiStreet declines #1544's renewal once both have signed this file, so only one of them bills.",
    ],
}
