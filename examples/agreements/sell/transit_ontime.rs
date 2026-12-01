// Transit sold by JalebiStreet, billed on on-time traffic only: the payment
// rule shared by every on-time transit file in this folder. Party 0 is the
// buyer, party 1 is JalebiStreet. The buyer pays `price` per Mb that crosses
// between the two, either way, every class, and arrives on time end to end;
// late and lost bytes are not billed. The first `free_mb` on-time Mb a round
// are what plain peering between the two already carries, and stay free.
// No refund: JalebiStreet never pays.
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
