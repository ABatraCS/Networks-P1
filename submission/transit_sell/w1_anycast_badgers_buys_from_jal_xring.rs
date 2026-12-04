//! W1: Anycast Badgers buys transit from JalebiStreet, including reach across the ring over
//! JalebiStreet's own microwave link (IXP 2 to IXP 6, from Round 7). $0.70 per on-time Mb
//! either way above 80 free Mb a round; late or lost Mb are not billed; cap $400; 1 round.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let on_time = up.on_time.min(up.bytes).saturating_add(down.on_time.min(down.bytes));
    // free_mb is in millionths of a Mb; one Mb is 125,000 bytes.
    let free = (input.term("free_mb").max(0) as u64) / 8;
    out.pay(0, 1, wire::per_mb(input.term("price"), on_time.saturating_sub(free)).max(0));
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["Anycast Badgers", "JalebiStreet"],
    links: [("Anycast Badgers", "JalebiStreet", "transit")],
    cap: 400,
    rounds: 1,
    terms: [("price", "$/Mb on time", 0.70), ("free_mb", "Mb", 80)],
    reads: [
        "Anycast Badgers buys transit from JalebiStreet, including reach across the ring.",
        "From Round 7 JalebiStreet has its own microwave link across the ring, IXP 2 to IXP 6 (12 ms), with transit customers at IXP 6.",
        "Also JalebiStreet's peers in both neighbouring sectors. Not the routes JalebiStreet buys from other networks across the ring.",
        "Anycast Badgers pays JalebiStreet $0.70 per Mb crossing between them, either way, that arrives on time, above 80 Mb a round, which stays free.",
        "Late or lost Mb are not billed. At most $400 a round. 1 round, then renews unless either side declines.",
    ],
}
