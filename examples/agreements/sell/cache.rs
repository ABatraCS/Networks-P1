// Cache access sold by JalebiStreet: the payment rule shared by every
// cache-access file in this folder. Party 0 is the team, party 1 is
// JalebiStreet (the cache's owner).
//
// A flat fee: `price` per Mb for `cache_mb`, the Mb a round the cache is
// expected to serve the team's homes. Nothing is metered: who is served
// by the cache is fixed by the joint bid, and the meter does not mark
// cache traffic. The fee is split equally over the round's 5 s epochs,
// and an epoch that overlaps any link outage of either party is free.
// JalebiStreet never pays.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 || input.epoch_ms == 0 {
        return out;
    }
    let epochs = (input.round_ms / input.epoch_ms).max(1);
    // cache_mb is in millionths of a Mb; one Mb is 125,000 bytes.
    let per_epoch = (input.term("cache_mb").max(0) as u64) / 8 / epochs;
    let mut billed: u64 = 0;
    for e in 0..epochs {
        let (start, end) = (e * input.epoch_ms, (e + 1) * input.epoch_ms);
        if !input.outages.iter().any(|o| o.start_ms < end && o.end_ms > start) {
            billed = billed.saturating_add(per_epoch);
        }
    }
    out.pay(0, 1, wire::per_mb(input.term("price"), billed).max(0));
    out
}
