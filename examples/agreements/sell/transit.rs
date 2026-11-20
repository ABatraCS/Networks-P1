// Transit sold by JalebiStreet: the payment rule shared by every transit
// file in this folder. Party 0 is the buyer, party 1 is JalebiStreet.
// The buyer pays `price` per Mb that crosses between the two, either way,
// every class, counted as bytes crossed. No refund: JalebiStreet never pays.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let (up, down) = (input.sum(0, 1, |_| true), input.sum(1, 0, |_| true));
    let bytes = up.bytes.saturating_add(down.bytes);
    out.pay(0, 1, wire::per_mb(input.term("price"), bytes).max(0));
    out
}
