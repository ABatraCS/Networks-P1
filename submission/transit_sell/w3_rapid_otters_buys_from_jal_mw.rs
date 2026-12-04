//! W3: Rapid Otters buys transit from JalebiStreet, agreed in chat with the
//! Auction 3 microwave joint bid (Rapid Otters 200 cr, JalebiStreet 262 cr).
//! $0.25 per Mb crossing either way; cap $100 a round; if under 70% of that
//! traffic arrives on time, JalebiStreet refunds $50 (never below $0). 3 rounds.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let bytes = up.bytes + down.bytes;
    let mut owed = wire::per_mb(input.term("price"), bytes);
    let on_time = (up.on_time + down.on_time) as i128;
    if bytes > 0 && on_time * 1_000_000 < input.term("min_on_time") as i128 * bytes as i128 {
        owed -= input.term("refund");
    }
    let mut out = input.out();
    if owed > 0 {
        out.pay(0, 1, owed);
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["Rapid Otters", "JalebiStreet"],
    links: [("Rapid Otters", "JalebiStreet", "transit")],
    cap: 100,
    rounds: 3,
    terms: [("price", "$/Mb", 0.25), ("min_on_time", "fraction", 0.70), ("refund", "$", 50.00)],
    reads: [
        "Rapid Otters buys transit from JalebiStreet.",
        "Rapid Otters pays JalebiStreet $0.25 for every Mb that crosses between them, either way.",
        "In a round where less than 70% of that traffic arrives on time, JalebiStreet pays $50 of it back (never below $0).",
        "At most $100 a round. 3 rounds, then renews unless either side declines.",
    ],
}
