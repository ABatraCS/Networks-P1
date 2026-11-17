//! World 1 transit offer: Anycast Badgers buys from JalebiStreet.
//! Charge crossed bytes in both directions, including direct, late and lost
//! traffic. No fixed fee, refund, state-dependent price or reverse payment.
//! The $900 cap is enforced here as well as by the platform.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let (buyer, seller) = (input.parties[0], input.parties[1]);
    let bytes = input
        .readings
        .iter()
        .filter(|r| (r.from == buyer && r.to == seller) || (r.from == seller && r.to == buyer))
        .fold(0u128, |n, r| n.saturating_add(r.bytes as u128));
    // Terms are microdollars per megabit; one byte is 8 / 1,000,000 Mb.
    let price = input.term("price").max(0) as u128;
    let charge = bytes.saturating_mul(price).saturating_mul(8) / 1_000_000;
    out.pay(0, 1, charge.min(900_000_000) as i64);
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["Anycast Badgers", "JalebiStreet"],
    links: [("Anycast Badgers", "JalebiStreet", "transit")],
    cap: 900,
    rounds: 3,
    terms: [("price", "$/Mb", 1.25)],
    reads: [
        "Anycast Badgers buys transit from JalebiStreet in World 1 over routes JalebiStreet announces.",
        "Anycast Badgers pays JalebiStreet $1.25 per Mb crossing between them in either direction, including direct traffic.",
        "The charge counts metered bytes crossed, including traffic later late or lost. There is no fixed fee or refund.",
        "Anycast Badgers pays at most $900 per round; JalebiStreet never pays under this file. No crossed bytes means no payment.",
        "Runs for three rounds, then renews for three rounds unless a party declines renewal under the platform rules. The price does not change with history.",
    ],
}
