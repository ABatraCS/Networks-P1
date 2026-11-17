//! Ordered backup links, JalebiStreet's purchase first.
//! Settlement is symmetric; link selection is not. The local kit uses only
//! the first backup direction per pair across all active agreements.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let charge = |buyer: usize, seller: usize| {
        let bytes = input.readings.iter()
            .filter(|r| r.from == input.parties[buyer] && r.to == input.parties[seller])
            .fold(0u128, |sum, r| sum.saturating_add(r.returned_on_time as u128));
        // Prices are microdollars/Mb; 125,000 bytes = 1 Mb. Widen before
        // summing or multiplying so extreme readings cannot reverse a bill.
        let usage = bytes.saturating_mul(input.term("price").max(0) as u128) / 125_000;
        usage.saturating_add(input.term("fee").max(0) as u128)
    };
    let (ours, theirs) = (charge(0, 1), charge(1, 0));
    // Net first, then cap at $40 = 40,000,000 microdollars. The equal
    // standby fees cancel, including in a round with no carried traffic.
    if ours >= theirs {
        out.pay(0, 1, (ours - theirs).min(40_000_000) as i64);
    } else {
        out.pay(1, 0, (theirs - ours).min(40_000_000) as i64);
    }
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["JalebiStreet", "Stray Lanterns"],
    links: [
        ("JalebiStreet", "Stray Lanterns", "backup"),
        ("Stray Lanterns", "JalebiStreet", "backup"),
    ],
    cap: 40,
    rounds: 3,
    terms: [("fee", "$", 1.00), ("price", "$/Mb", 0.10)],
    reads: [
        "Backup links are listed with JalebiStreet buying first and Stray Lanterns buying second.",
        "The local kit uses only the first backup direction per pair: JalebiStreet gets backup; the second entry gives Stray Lanterns no backup route.",
        "Each party owes the other $1 per round plus $0.10/Mb of its own traffic carried between its towns that arrives on time, across all classes.",
        "The two standby fees cancel. Usage payments are netted. Late or lost traffic has no usage charge; there are no refunds.",
        "Either party pays at most $40 net per round. 3 rounds, then renews unless either party declines. Existing peering is unchanged.",
        "An earlier active backup link between these parties takes precedence in the kit. Live route selection and seller forwarding must be checked separately.",
    ],
}
