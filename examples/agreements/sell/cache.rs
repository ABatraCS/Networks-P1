// Cache access sold by JalebiStreet: the payment rule shared by every
// cache-access file in this folder. Party 0 is the team, party 1 is
// JalebiStreet (the cache's owner).
//
// The fee is `price` per Mb for `cache_mb`, the Mb a round the cache is
// expected to serve the team's homes, scaled by how much of JalebiStreet's
// Web and Video to the team arrived on time over the whole round. The meter
// does not mark cache traffic, so this on-time share of all Web and Video
// from JalebiStreet to the team stands in for the cache's delivery: an
// outage or loss lowers it, and nothing sent means no fee.
// JalebiStreet never pays.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

const WEB: u8 = 1;
const VIDEO: u8 = 2;

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let (us, team) = (input.as_id(1), input.as_id(0));
    let (mut sent, mut on_time) = (0u64, 0u64);
    for r in input.readings.iter().filter(|r| r.from == us && r.to == team && (r.class == WEB || r.class == VIDEO)) {
        sent = sent.saturating_add(r.bytes);
        on_time = on_time.saturating_add(r.on_time.min(r.bytes));
    }
    if sent == 0 {
        return out;
    }
    // cache_mb is in millionths of a Mb; one Mb is 125,000 bytes.
    let full = (input.term("cache_mb").max(0) as u64) / 8;
    let billed = (full as u128 * on_time as u128 / sent as u128) as u64;
    out.pay(0, 1, wire::per_mb(input.term("price"), billed).max(0));
    out
}
