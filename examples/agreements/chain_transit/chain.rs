// Ordered-chain transit: the payment rule shared by every draft in this
// folder. Each draft's src/lib.rs defines `CAP` (the file's cap, in
// millionths), includes this file, and calls `agreement_program!` with
// `settle: settle`. Edit the rule here, then run build.py.
//
// Parties, in order: P0 (the buyer at the head), P1, P2 and, in a 4-party
// file, P3. Leg k is the border between P(k-1) and Pk; on every leg P(k-1)
// buys transit from Pk. Only on-time bytes are billed (late and lost are
// free). Class ids (rules.json): 1 Web, 2 Video, 3 Calls, 4 Trading.
//
// 1. Leg k, both directions: P(k-1) pays Pk per on-time Mb. Leg 1 uses
//    `price` for classes 1-3 and `trading_price` for Trading; later legs
//    use `far_price` for every class, Trading included.
// 2. Passed-on traffic: for k >= 2, P0 repays P(k-1) `far_price` per Mb of
//    P0's traffic estimated to have crossed leg k (P(k-1) paid Pk for it
//    under 1). See `passed_on` for the estimate and why it overstates.
// 3. Payments are summed per ordered pair of parties, and each pair's total
//    is clamped to [0, CAP]. The host then scales every payment down by one
//    factor if a party's net payment is over the cap it signed.
// 4. Any number of parties other than 3 or 4: nobody pays.
use std::collections::BTreeMap;
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

/// Class id of Trading (rules.json).
const TRADING: u8 = 4;

type Flow = BTreeMap<(u32, u8), u64>;

/// On-time bytes from party `from` to party `to`, per (epoch, class).
fn on_time(input: &SettleInput2W, from: usize, to: usize) -> Flow {
    let (f, t) = (input.as_id(from), input.as_id(to));
    let mut m = Flow::new();
    for r in input.readings.iter().filter(|r| r.from == f && r.to == t) {
        let e = m.entry((r.epoch, r.class)).or_insert(0u64);
        *e = e.saturating_add(r.on_time);
    }
    m
}

/// Total bytes in `m` whose class satisfies `keep`.
fn total(m: &Flow, keep: impl Fn(u8) -> bool) -> u64 {
    m.iter().filter(|((_, c), _)| keep(*c)).fold(0u64, |s, (_, v)| s.saturating_add(*v))
}

/// Estimated bytes of P0's traffic that crossed a whole run of borders:
/// per (epoch, class), the smallest of the borders in `path` (a key missing
/// from any border counts as 0), summed.
///
/// Outbound over leg k, `path` is P0->P1, P1->P2, ..., P(k-1)->Pk; inbound,
/// Pk->P(k-1), ..., P1->P0. A meter reading has no destination, so this is
/// an upper bound, not a measurement: it overstates when a middle party's
/// own traffic on the far border is larger than P0's traffic through it
/// (then all of P0's traffic with that party counts as passed on, including
/// traffic that ended at the party itself). It can never exceed what P0
/// sent or received, nor what crossed leg k. The team has not yet chosen a
/// fix (keep the bound; cap the counted share with a term; an agreed flat
/// share).
fn passed_on(path: &[&Flow]) -> u64 {
    let Some((first, rest)) = path.split_first() else { return 0 };
    first
        .iter()
        .map(|(k, v)| rest.iter().fold(*v, |m, b| m.min(b.get(k).copied().unwrap_or(0))))
        .fold(0u64, |s, v| s.saturating_add(v))
}

/// `price` (millionths of a dollar per Mb) times `bytes`, in millionths,
/// saturating instead of wrapping (wire::per_mb wraps on huge readings).
fn per_mb(price: i64, bytes: u64) -> i64 {
    let v = (price.max(0) as i128).saturating_mul(bytes as i128).saturating_mul(8) / 1_000_000;
    v.min(i64::MAX as i128) as i64
}

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    let n = input.parties.len();
    if n != 3 && n != 4 {
        return out;
    }
    let price = input.term("price").max(0);
    let far_price = input.term("far_price").max(0);
    let trading_price = input.term("trading_price").max(0);
    // fwd[i]: P(i) -> P(i+1); back[i]: P(i+1) -> P(i). Index i is leg i+1.
    let fwd: Vec<Flow> = (1..n).map(|k| on_time(input, k - 1, k)).collect();
    let back: Vec<Flow> = (1..n).map(|k| on_time(input, k, k - 1)).collect();
    let mut owed = [[0i64; 4]; 4];
    let add = |owed: &mut [[i64; 4]; 4], from: usize, to: usize, v: i64| {
        owed[from][to] = owed[from][to].saturating_add(v);
    };
    // 1. Each leg, both directions.
    for k in 1..n {
        let (f, b) = (&fwd[k - 1], &back[k - 1]);
        if k == 1 {
            let bulk = total(f, |c| c != TRADING).saturating_add(total(b, |c| c != TRADING));
            let trading = total(f, |c| c == TRADING).saturating_add(total(b, |c| c == TRADING));
            add(&mut owed, 0, 1, per_mb(price, bulk));
            add(&mut owed, 0, 1, per_mb(trading_price, trading));
        } else {
            let all = total(f, |_| true).saturating_add(total(b, |_| true));
            add(&mut owed, k - 1, k, per_mb(far_price, all));
        }
    }
    // 2. P0 repays P(k-1) for what it passed on over leg k.
    for k in 2..n {
        let out_path: Vec<&Flow> = fwd[..k].iter().collect();
        let in_path: Vec<&Flow> = back[..k].iter().rev().collect();
        let through = passed_on(&out_path).saturating_add(passed_on(&in_path));
        add(&mut owed, 0, k - 1, per_mb(far_price, through));
    }
    // 3. Clamp each pair's total to [0, CAP].
    for from in 0..n {
        for to in 0..n {
            let v = owed[from][to].clamp(0, CAP);
            if v > 0 {
                out.pay(from, to, v);
            }
        }
    }
    out
}
