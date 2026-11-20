// Cache access sold by JalebiStreet: the payment rule shared by every
// cache-access file in this folder. Party 0 is the team, party 1 is
// JalebiStreet (the cache's owner).
//
// The meter does not mark cache traffic, so the rule estimates it as what
// JalebiStreet sends the team beyond what it receives from it:
//
//   per 5 s epoch: max(0, on-time Web+Video bytes JalebiStreet -> team
//                         - Web+Video bytes team -> JalebiStreet)
//
// The first free_mb of that estimate each round is free (shared equally
// between the epochs): ordinary traffic between two networks is not exactly
// balanced, and that gap is not cache traffic.
// Each epoch bills at most max_mb / (number of epochs in the round).
// An epoch that overlaps any link outage of either party is free.
// The team pays `price` per Mb of the sum. JalebiStreet never pays.
// Class ids (rules.json): 1 Web, 2 Video.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 || input.epoch_ms == 0 {
        return out;
    }
    let (team, owner) = (input.as_id(0), input.as_id(1));
    let epochs = (input.round_ms / input.epoch_ms).max(1);
    // max_mb is in millionths of a Mb; one Mb is 125,000 bytes.
    let max_bytes = (input.term("max_mb").max(0) as u64) / 8;
    let per_epoch = max_bytes / epochs;
    let free_epoch = (input.term("free_mb").max(0) as u64) / 8 / epochs;
    let mut billed: u64 = 0;
    for e in 0..epochs {
        let (start, end) = (e * input.epoch_ms, (e + 1) * input.epoch_ms);
        if input.outages.iter().any(|o| o.start_ms < end && o.end_ms > start) {
            continue;
        }
        let (mut sent, mut got) = (0u64, 0u64);
        for r in input.readings.iter().filter(|r| r.epoch as u64 == e && (r.class == 1 || r.class == 2)) {
            if r.from == owner && r.to == team {
                sent = sent.saturating_add(r.on_time);
            } else if r.from == team && r.to == owner {
                got = got.saturating_add(r.bytes);
            }
        }
        billed = billed.saturating_add(sent.saturating_sub(got).saturating_sub(free_epoch).min(per_epoch));
    }
    out.pay(0, 1, wire::per_mb(input.term("price"), billed).max(0));
    out
}
