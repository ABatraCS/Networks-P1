//! W1: bevo_baddies buys transit from JalebiStreet over JalebiStreet's microwave link
//! (Auction 3, bevo_baddies co-paid 200 cr). $0.20 per on-time Mb either way; late or
//! lost Mb are free; cap $120 a round; 1 round, renewing.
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
    parties: ["bevo_baddies", "JalebiStreet"],
    links: [("bevo_baddies", "JalebiStreet", "transit")],
    cap: 120,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.20)],
    reads: [
        "bevo_baddies buys transit from JalebiStreet over JalebiStreet's World 1 microwave link across the ring.",
        "bevo_baddies pays JalebiStreet $0.20 for every Mb crossing between them, in either direction, that arrives on time end to end. Late or lost traffic costs nothing.",
        "At most $120 a round. 1 round, then renews unless either side declines.",
    ],
}
