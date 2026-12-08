//! W1: jknetwork buys transit from JalebiStreet over JalebiStreet's microwave link.
//! Counter to jknetwork's #1942. $0.70 per on-time Mb either way; late or
//! lost Mb are free; cap $200 a round (as in #1942); 1 round, renewing.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let owed = wire::per_mb(input.term("price"), up.on_time + down.on_time);
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["jknetwork", "JalebiStreet"],
    links: [("jknetwork", "JalebiStreet", "transit")],
    cap: 200,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.70)],
    reads: [
        "jknetwork buys transit from JalebiStreet in World 1, over JalebiStreet's microwave link across the ring (IXP 6 to IXP 2).",
        "Reaches JalebiStreet, its peers and its transit customers. Not the routes JalebiStreet buys from other networks.",
        "jknetwork pays JalebiStreet $0.70 for every Mb crossing between them, in either direction, that arrives on time end to end. Late or lost traffic costs nothing.",
        "At most $200 a round. No fixed fee or minimum. 1 round, then renews unless either side declines.",
        "This replaces the open offer #1942. Sign this file or #1942, not both.",
    ],
}
