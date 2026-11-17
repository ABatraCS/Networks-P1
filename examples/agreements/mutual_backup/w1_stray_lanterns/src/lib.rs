//! Mutual backup transit between JalebiStreet (party 0) and Stray Lanterns (party 1).
//! Each side buys backup from the other; each direction settles the same way.
//!
//! Per direction (buyer b, seller s), every round:
//! - b pays s a per-class price per Mb of b's own traffic that s carried
//!   between b's two towns and that arrived on time (`returned_on_time`);
//!   late or lost Mb are free. Classes: 1 Web, 2 Video, 3 Calls, 4 Trading.
//! - if s carried at least `min_mb` of it (all classes) and less than
//!   `min_on_time` of it arrived on time, s pays b `refund` that round.
//! The two directions are netted into one payment; the platform caps it at `cap`.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

const PRICES: [(u8, &str); 4] = [(1, "price_web"), (2, "price_video"), (3, "price_calls"), (4, "price_trading")];

/// What buyer `b` owes seller `s` this round (negative: s owes b).
fn owed(input: &SettleInput2W, b: usize, s: usize) -> i64 {
    let (from, to) = (input.as_id(b), input.as_id(s));
    let mut owed = 0i64;
    let (mut returned, mut on_time) = (0u64, 0u64);
    for r in input.readings.iter().filter(|r| r.from == from && r.to == to) {
        returned += r.returned;
        on_time += r.returned_on_time;
        if let Some((_, name)) = PRICES.iter().find(|(c, _)| *c == r.class) {
            owed += wire::per_mb(input.term(name), r.returned_on_time);
        }
    }
    let carried = wire::per_mb(1_000_000, returned); // Mb, in millionths
    let late = (on_time as i128) * 1_000_000 < input.term("min_on_time") as i128 * returned as i128;
    if carried >= input.term("min_mb") && late {
        owed -= input.term("refund");
    }
    owed
}

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    out.pay(0, 1, owed(input, 0, 1)); // JalebiStreet buys from Stray Lanterns
    out.pay(1, 0, owed(input, 1, 0)); // Stray Lanterns buys from JalebiStreet
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "Stray Lanterns"],
    links: [("JalebiStreet", "Stray Lanterns", "backup"), ("Stray Lanterns", "JalebiStreet", "backup")],
    cap: 200,
    rounds: 3,
    terms: [
        ("price_web", "$/Mb", 0.80), ("price_video", "$/Mb", 0.80),
        ("price_calls", "$/Mb", 20.00), ("price_trading", "$/Mb", 5.00),
        ("min_on_time", "fraction", 0.90), ("refund", "$", 60.00), ("min_mb", "Mb", 5.00),
    ],
    reads: [
        "Mutual backup: JalebiStreet and Stray Lanterns each buy backup transit from the other, between the buyer's own two towns.",
        "No standby fee: you pay only in a round the other side actually carries your traffic.",
        "The buyer pays per Mb of its own traffic carried between its towns that arrived on time: Web $0.80, Video $0.80, Calls $20, Trading $5. Late or lost Mb are free.",
        "Every price is below what that Mb earns the buyer, so it always pays to send all classes over the backup.",
        "If the seller carried at least 5 Mb in a round and under 90% arrived on time, the seller pays the buyer a $60 refund that round.",
        "Both directions settle the same way and are netted into one payment. Each party pays at most $200 in a round.",
        "3 rounds, then renews unless either side declines.",
    ],
}
