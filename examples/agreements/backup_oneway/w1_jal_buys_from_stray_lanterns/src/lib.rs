//! One-way backup transit: JalebiStreet (party 0) buys backup from Stray Lanterns (party 1)
//! between JalebiStreet's two towns.
//!
//! Every round, per traffic class (1 Web, 2 Video, 3 Calls, 4 Trading), over
//! JalebiStreet's own traffic that Stray Lanterns carried between JalebiStreet's towns (`returned`):
//! - JalebiStreet pays the class price per Mb that arrived on time;
//! - Stray Lanterns pays JalebiStreet the same class price per Mb that arrived late or was lost.
//! The platform caps what either side pays in a round at `cap`.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

const PRICES: [(u8, &str); 4] = [(1, "price_web"), (2, "price_video"), (3, "price_calls"), (4, "price_trading")];

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (buyer, seller) = (input.as_id(0), input.as_id(1));
    let mut owed = 0i64;
    for r in input.readings.iter().filter(|r| r.from == buyer && r.to == seller) {
        if let Some((_, name)) = PRICES.iter().find(|(c, _)| *c == r.class) {
            let late = r.returned.saturating_sub(r.returned_on_time);
            owed += wire::per_mb(input.term(name), r.returned_on_time) - wire::per_mb(input.term(name), late);
        }
    }
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "Stray Lanterns"],
    links: [("JalebiStreet", "Stray Lanterns", "backup")],
    cap: 200,
    rounds: 1,
    terms: [
        ("price_web", "$/Mb", 0.50), ("price_video", "$/Mb", 0.50),
        ("price_calls", "$/Mb", 10.00), ("price_trading", "$/Mb", 3.00),
    ],
    reads: [
        "JalebiStreet buys backup transit from Stray Lanterns, between JalebiStreet's own two towns.",
        "No standby fee: JalebiStreet pays only in a round Stray Lanterns actually carries its traffic.",
        "JalebiStreet pays per Mb of its own traffic Stray Lanterns carried between its towns that arrived on time: Web $0.50, Video $0.50, Calls $10, Trading $3.",
        "For every such Mb that arrived late or was lost, Stray Lanterns pays JalebiStreet the same price back.",
        "Each side pays at most $200 in a round. 1 round, then renews unless either side declines.",
    ],
}
