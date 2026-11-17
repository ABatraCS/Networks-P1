//! Mutual transit: party 0 and party 1 each buy transit from the other.
//!
//! The meters show only which way a byte crossed, never whose transit it
//! was, so each side pays for what it hands the other ("sender pays"):
//!
//! - For every Mb party `s` sends into party `c` that arrives on time end to
//!   end, `s` pays `c` the `price`. Late or lost Mb are free.
//! - Mb that come straight back into the AS they left (`returned`) are a
//!   backup service, not transit, and are left out here.
//! - In a round where `c` was handed at least `min_mb` of `s`'s traffic and
//!   less than `min_on_time` of it arrived on time, `c` pays `s` the `refund`.
//!
//! The two directions are netted into one payment; the platform caps what
//! each party pays at the signed cap. Equal traffic both ways pays nothing.
//!
//! Routing: the game keeps one relationship per pair, from the FIRST
//! peer/transit link listed (across all of a pair's agreements). With the
//! links below, party 0 sees party 1 as its provider and party 1 sees party
//! 0 as its customer, so party 1 (on the usual rule) announces everything to
//! party 0. For party 1 to get transit too, party 0's switch must announce
//! all its routes to party 1: see `MUTUAL_TRANSIT` in
//! `examples/a4_switch/src/policy_rules.rs`. List our team first.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

/// What sender `s` owes carrier `c` this round (negative: `c` owes `s`).
fn owed(input: &SettleInput2W, s: usize, c: usize) -> i64 {
    let (from, to) = (input.as_id(s), input.as_id(c));
    let (mut handed, mut on_time) = (0u64, 0u64);
    for r in input.readings.iter().filter(|r| r.from == from && r.to == to) {
        handed = handed.saturating_add(r.bytes.saturating_sub(r.returned));
        on_time = on_time.saturating_add(r.on_time.saturating_sub(r.returned_on_time));
    }
    let mut owed = wire::per_mb(input.term("price"), on_time);
    let handed_mb = wire::per_mb(1_000_000, handed); // Mb, in millionths
    let poor = (on_time as i128) * 1_000_000 < input.term("min_on_time") as i128 * handed as i128;
    if handed > 0 && handed_mb >= input.term("min_mb") && poor {
        owed -= input.term("refund");
    }
    owed
}

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    out.pay(0, 1, owed(input, 0, 1)); // party 0's transit through party 1
    out.pay(1, 0, owed(input, 1, 0)); // party 1's transit through party 0
    out
}

// A starter: put the two team codes (ours first), world and numbers in.
switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["AAA", "BBB"],
    links: [("AAA", "BBB", "transit"), ("BBB", "AAA", "transit")],
    cap: 60,
    rounds: 2,
    terms: [
        ("price", "$/Mb", 0.30), ("min_on_time", "fraction", 0.90),
        ("refund", "$", 10.00), ("min_mb", "Mb", 5.00),
    ],
    reads: [
        "Mutual transit: AAA and BBB each buy transit from the other and each announces all its routes to the other.",
        "Each side pays the price for every Mb it sends the other that arrives on time. Late or lost Mb are free.",
        "Traffic that comes straight back into the AS it left (backup) is not billed here.",
        "If a side was handed at least min_mb in a round and under min_on_time of it was on time, it pays the sender the refund.",
        "Both directions are netted into one payment; equal traffic both ways pays nothing. Each side pays at most the cap in a round.",
        "The game uses the first link for routing: BBB treats AAA as a customer, and AAA's switch announces everything to BBB.",
    ],
}
