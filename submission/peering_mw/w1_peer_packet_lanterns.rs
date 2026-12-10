//! W1 peering between JalebiStreet and Packet Lanterns at IXP 6, over JalebiStreet's microwave link (from Round 7).
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out() // nobody pays
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "Packet Lanterns"],
    links: [("JalebiStreet", "Packet Lanterns", "peer")],
    cap: 0,
    rounds: 3,
    terms: [],
    reads: [
        "JalebiStreet and Packet Lanterns peer at IXP 6, over JalebiStreet's microwave link across the ring (12 ms to JalebiStreet's IXP 2 hub).",
        "Each carries traffic to the other's own network and customers. Nobody pays.",
        "3 rounds, then renews unless either side declines.",
    ],
}
