//! World 1: LAN Lords (party 0, AS10) and JalebiStreet (party 1, AS5), paid peering.
//! The terms LAN Lords proposed in chat on 2026-11-11/12: $0.25/Mb above 1.25:1.
//! Whichever side sends more than 1.25x what it receives pays the other
//! $0.25 for each Mb of the excess. Only one side can owe in a round.
use switch_program_sdk::wire::{self, SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    let mut out = input.out();
    if input.parties.len() != 2 {
        return out;
    }
    let a_sends = input.sum(0, 1, |_| true).bytes as i128;
    let b_sends = input.sum(1, 0, |_| true).bytes as i128;
    let ratio = input.term("ratio") as i128;
    // Excess over ratio x received; the ratio is in millionths.
    let excess = |sent: i128, got: i128| ((sent * 1_000_000 - ratio * got) / 1_000_000).max(0) as u64;
    out.pay(0, 1, wire::per_mb(input.term("price"), excess(a_sends, b_sends)).max(0));
    out.pay(1, 0, wire::per_mb(input.term("price"), excess(b_sends, a_sends)).max(0));
    out
}

switch_program_sdk::agreement_program! {
    settle: settle,
    world: 1,
    parties: ["LAN Lords", "JalebiStreet"],
    links: [("LAN Lords", "JalebiStreet", "peer")],
    cap: 100,
    rounds: 3,
    terms: [("ratio", "times", 1.25), ("price", "$/Mb", 0.25)],
    reads: [
        "LAN Lords and JalebiStreet peer. At most $100 a round. 3 rounds, then renews unless either side declines.",
        "Each side may send up to 1.25 times what it receives from the other, unpaid.",
        "A side that sends more pays the other $0.25 for every Mb over that, counted on all traffic between them, both ways, every class.",
        "In Rounds 2 and 3 the link carried about 80-86 Mb each way a round, within 1.25:1, so at those volumes neither side pays.",
    ],
}

#[cfg(test)]
mod tests {
    use super::*;
    use switch_program_sdk::wire::ReadingW;

    const LAN: u32 = 10;
    const JAL: u32 = 5;
    const DOLLAR: f64 = 1e6;

    fn r(from: u32, to: u32, bytes: u64) -> ReadingW {
        ReadingW { from, to, epoch: 0, class: 1, bytes, on_time: bytes, ..Default::default() }
    }

    fn input(readings: Vec<ReadingW>) -> SettleInput2W {
        SettleInput2W {
            parties: vec![LAN, JAL],
            links: vec![(0, 1, wire::A4_LINK_PEER)],
            terms: vec![("ratio".into(), 1_250_000), ("price".into(), 250_000)],
            epoch_ms: 5000,
            round_ms: 10_000,
            readings,
            ..Default::default()
        }
    }

    /// (LAN Lords pays, JalebiStreet pays), in dollars. `pay` is net per
    /// party: the receiver shows the same amount negative.
    fn paid(i: &SettleInput2W) -> (f64, f64) {
        let o = settle(i);
        assert_eq!(o.pay[0] + o.pay[1], 0, "payments must balance");
        (o.pay[0].max(0) as f64 / DOLLAR, o.pay[1].max(0) as f64 / DOLLAR)
    }

    #[test]
    fn round_2_readings_pay_nothing() {
        // readings-w1-r2.csv totals: AS5 -> AS10 10.56 MB, AS10 -> AS5 10.41 MB.
        assert_eq!(paid(&input(vec![r(JAL, LAN, 10_560_000), r(LAN, JAL, 10_410_000)])), (0.0, 0.0));
    }

    #[test]
    fn round_3_readings_pay_nothing() {
        // readings-w1-r3.csv totals: AS5 -> AS10 10.07 MB, AS10 -> AS5 10.72 MB.
        assert_eq!(paid(&input(vec![r(JAL, LAN, 10_070_000), r(LAN, JAL, 10_720_000)])), (0.0, 0.0));
    }

    #[test]
    fn heavy_sender_pays_for_the_excess_only() {
        // We send 160 Mb, receive 80: excess 160 - 1.25 x 80 = 60 Mb x $0.25 = $15.
        let (lan, jal) = paid(&input(vec![r(JAL, LAN, 20_000_000), r(LAN, JAL, 10_000_000)]));
        assert_eq!(lan, 0.0);
        assert!((jal - 15.0).abs() < 1e-6, "{jal}");
        // And the mirror image.
        let (lan, jal) = paid(&input(vec![r(LAN, JAL, 20_000_000), r(JAL, LAN, 10_000_000)]));
        assert!((lan - 15.0).abs() < 1e-6, "{lan}");
        assert_eq!(jal, 0.0);
    }

    #[test]
    fn one_way_traffic_and_no_traffic() {
        assert_eq!(paid(&input(vec![])), (0.0, 0.0));
        // 80 Mb one way, nothing back: $20.
        assert!((paid(&input(vec![r(LAN, JAL, 10_000_000)])).0 - 20.0).abs() < 1e-6);
    }
}
