// One-way backup transit: party 0 buys backup from party 1, between party 0's
// own two towns. Per traffic class (1 Web, 2 Video, 3 Calls, 4 Trading), the
// buyer pays the class price per Mb of its own traffic the seller carried
// between its towns (`returned`) that arrived on time. Late or lost Mb are
// not paid for and nothing is paid back. The seller never pays.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

const PRICES: [(u8, &str); 4] = [(1, "price_web"), (2, "price_video"), (3, "price_calls"), (4, "price_trading")];

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let (buyer, seller) = (input.as_id(0), input.as_id(1));
    let mut owed = 0i64;
    for r in input.readings.iter().filter(|r| r.from == buyer && r.to == seller) {
        if let Some((_, name)) = PRICES.iter().find(|(c, _)| *c == r.class) {
            owed += wire::per_mb(input.term(name), r.returned_on_time);
        }
    }
    let mut out = input.out();
    out.pay(0, 1, owed);
    out
}
