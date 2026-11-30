// Transit sold by JalebiStreet: the payment rule shared by every transit
// file in this folder. Party 0 is the buyer, party 1 is JalebiStreet.
// The buyer pays `price` per Mb that crosses between the two, either way,
// every class, above `free_mb` a round: the first `free_mb` Mb are what
// plain peering between the two already carries, and stay free.
// No refund: JalebiStreet never pays.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let bytes = up.bytes.saturating_add(down.bytes);
    // free_mb is in millionths of a Mb; one Mb is 125,000 bytes.
    let free = (input.term("free_mb").max(0) as u64) / 8;
    out.pay(0, 1, wire::per_mb(input.term("price"), bytes.saturating_sub(free)).max(0));
    out
}
