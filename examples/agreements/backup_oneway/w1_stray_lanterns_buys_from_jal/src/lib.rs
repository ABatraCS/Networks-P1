//! One-way backup transit: Stray Lanterns (party 0) buys backup from JalebiStreet (party 1)
//! between Stray Lanterns's two towns.
//!
//! Every round, per traffic class (1 Web, 2 Video, 3 Calls, 4 Trading), over
//! Stray Lanterns's own traffic that JalebiStreet carried between Stray Lanterns's towns (`returned`):
//! - Stray Lanterns pays the class price per Mb that arrived on time;
//! - JalebiStreet pays Stray Lanterns the same class price per Mb that arrived late or was lost, except Trading.
//! The platform caps what either side pays in a round at `cap`.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

const PRICES: [(u8, &str); 4] = [(1, "price_web"), (2, "price_video"), (3, "price_calls"), (4, "price_trading")];

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (buyer, seller) = (input.as_id(0), input.as_id(1));
    let mut owed = 0i64;
    for r in input.readings.iter().filter(|r| r.from == buyer && r.to == seller) {
        if let Some((_, name)) = PRICES.iter().find(|(c, _)| *c == r.class) {
            let late = r.returned.saturating_sub(r.returned_on_time);
            let refunded = if r.class == 4 { 0 } else { late }; // no refund on Trading
            owed += wire::per_mb(input.term(name), r.returned_on_time) - wire::per_mb(input.term(name), refunded);
        }
    }
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["Stray Lanterns", "JalebiStreet"],
    links: [("Stray Lanterns", "JalebiStreet", "backup")],
    cap: 100,
    rounds: 1,
    terms: [
        ("price_web", "$/Mb", 0.80), ("price_video", "$/Mb", 0.80),
        ("price_calls", "$/Mb", 20.00), ("price_trading", "$/Mb", 5.00),
    ],
    reads: [
        "Stray Lanterns buys backup transit from JalebiStreet, between Stray Lanterns's own two towns.",
        "No standby fee: Stray Lanterns pays only in a round JalebiStreet actually carries its traffic.",
        "Stray Lanterns pays per Mb of its own traffic JalebiStreet carried between its towns that arrived on time: Web $0.80, Video $0.80, Calls $20, Trading $5.",
        "For every such Mb that arrived late or was lost, JalebiStreet pays Stray Lanterns the same price back (Web, Video and Calls; not Trading).",
        "Each side pays at most $100 in a round. 1 round, then renews unless either side declines.",
    ],
}
