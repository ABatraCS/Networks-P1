//! W3 Auction 3 joint bid on the microwave link, with Rapid Otters' transit in the same file.
//! JalebiStreet (party 0) owns the link. After the auction Rapid Otters (party 1) buys transit:
//! $0.25 per Mb crossing between them either way, cap $100 a round, and JalebiStreet refunds $50
//! in a round where under 70% of that traffic arrives on time (never below $0).
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (a, b) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let bytes = a.bytes + b.bytes;
    let mut owed = wire::per_mb(input.term("price"), bytes);
    let on_time = (a.on_time + b.on_time) as i128;
    if bytes > 0 && on_time * 1_000_000 < input.term("min_on_time") as i128 * bytes as i128 {
        owed -= input.term("refund");
    }
    let mut out = input.out();
    if owed > 0 {
        out.pay(1, 0, owed); // Rapid Otters pays JalebiStreet
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 3,
    parties: ["JalebiStreet", "Rapid Otters"],
    links: [("Rapid Otters", "JalebiStreet", "transit")],
    cap: 100,
    rounds: 3, // a joint bid that wins runs to the end of the season whatever this says
    terms: [
        ("bid", "cross_ring.microwave", 462),
        ("share_1", "cr", 262),
        ("share_2", "cr", 200),
        ("price", "$/Mb", 0.25),
        ("min_on_time", "fraction", 0.70),
        ("refund", "$", 50.00),
    ],
    reads: [
        "A joint bid of 462 cr on the microwave link across the ring: JalebiStreet 262, Rapid Otters 200.",
        "JalebiStreet owns the link (50 Mb/s, 12 ms) and installs it from one of its hubs to IXP 7 or IXP 0; Rapid Otters has a hub at both.",
        "After the auction Rapid Otters buys transit from JalebiStreet: $0.25 for every Mb that crosses between them, either way, at most $100 a round.",
        "In a round where less than 70% of that traffic arrives on time, JalebiStreet pays $50 of it back (never below $0).",
    ],
}
