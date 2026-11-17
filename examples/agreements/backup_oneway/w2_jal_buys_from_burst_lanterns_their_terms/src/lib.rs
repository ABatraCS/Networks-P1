//! One-way backup: JalebiStreet (party 0) buys backup transit from Burst
//! Lanterns (party 1) between JalebiStreet's two towns, on the terms Burst
//! Lanterns proposed in file #671 with the roles reversed:
//! a standby `fee` every round, plus `price` per Mb of JalebiStreet's own
//! traffic that Burst Lanterns carried between its towns and that arrived
//! on time (`returned_on_time`, all classes). Late or lost Mb are free.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let carried = input.sum(0, 1, |_| true);
    let owed = input.term("fee") + wire::per_mb(input.term("price"), carried.returned_on_time);
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 2,
    parties: ["JalebiStreet", "Burst Lanterns"],
    links: [("JalebiStreet", "Burst Lanterns", "backup")],
    cap: 40,
    rounds: 3,
    terms: [("fee", "$", 1.00), ("price", "$/Mb", 0.10)],
    reads: [
        "JalebiStreet buys backup transit from Burst Lanterns between JalebiStreet's two towns.",
        "JalebiStreet pays Burst Lanterns a $1 standby fee each round, whether used or not.",
        "JalebiStreet also pays $0.10/Mb of its own traffic carried by Burst Lanterns that arrives on time; late or lost traffic has no usage charge.",
        "JalebiStreet pays at most $40 total per round. Burst Lanterns pays nothing.",
        "3 rounds, then renews unless either party declines. Existing peering is unchanged.",
    ],
}
