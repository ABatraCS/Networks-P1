# Refund probe: how our agreement wasms bill late and lost traffic (2026-12-09)

`tests/a4_refund_probe.rs` runs each agreement's wasm on three synthetic rounds and prints what party 0 pays
(negative: receives). Traffic goes both ways, 10 epochs, Web class; for a backup file, all of the buyer's traffic
is marked `returned`. Caps are left off, so the numbers show the formula, not the cap.

- **on_time**: every Mb arrives on time
- **half_late** / **half_lost**: half of every epoch's Mb arrives late, or is lost

What the runs show: if half_late equals on_time, every Mb is billed; if it is half of on_time, late and lost
traffic is free; if it is less than half, the file pays a refund.

Wasms: 16 are the exact uploaded files, matched by sha256 with `runs/state.json` (read 2026-12-10 00:30 UTC).
#714 has no local copy of the uploaded wasm, so it was rebuilt from
`examples/agreements/backup_oneway/w4_boneless_buys_from_jal`, whose `reads` match the signed file word for word.
#2014 caps itself at $150, so it was run at 5 Mb an epoch (`PROBE_MB_PER_EPOCH=5`). The other files (open offers,
files proposed by other teams, files from older commits) have no matching local wasm and were not probed.

| File | Us | on_time | half_late | half_lost | Result | Dashboard tier |
|---|---|---|---|---|---|---|
| #1614 W1 network | sell | 1472 | 1472 | 1472 | every Mb billed | green |
| #1616 W2 Burst Lanterns | sell | 1564 | 1564 | 1564 | every Mb billed | green |
| #894 W2 GPT 2 | sell | 1000 | 1000 | 1000 | every Mb billed | green |
| #897 W4 GPT 2 | sell | 1000 | 1000 | 1000 | every Mb billed | green |
| #1815 W1 bevo_baddies | sell | 400 | 200 | 200 | late/lost free | yellow |
| #1825 W1 boneless | sell | 1344 | 644 | 644 | late/lost free | yellow |
| #1826 W1 Claude 1 | sell | 1344 | 644 | 644 | late/lost free | yellow |
| #1480 W3 spatulameow cache | sell | 90 | 45 | 45 | late/lost free | yellow |
| #1529 W2 spatulameow cache | sell | 90 | 45 | 45 | late/lost free | yellow |
| #509 W4 123455 | sell | 1000 | 950 | 950 | $50 refund under 90% on time | red |
| #714 W4 boneless backup | sell | 800 | 0 | 0 | refund per Mb: each late Mb cancels an on-time Mb | red |
| #2014 W2 GPT 1 | buy | 50 | 25 | 25 | late/lost free | yellow |
| #1619 W1 network backup | buy | 600 | 300 | 300 | late/lost free | yellow |
| #1270 W2 bevo_baddies backup | buy | 700 | 350 | 350 | late/lost free | yellow |
| #1272 W3 jknetwork backup | buy | 600 | 300 | 300 | late/lost free | yellow |
| #498 W2 RedBull | buy | 1700 | 1700 | 1700 | every Mb billed | red |
| #434 W2 123455 | buy | −1700 (party 0 is 123455) | −1690 | −1690 | $10 refund under 70% on time | green |

All 17 runs agree with the dashboard tier. #714 does not make late traffic free: boneless pays $0.80 for each
on-time Web Mb, and JalebiStreet pays $0.80 back for each late or lost one (not for Trading). With half the traffic
late, the bill is $0, not half. The $100 cap limits what either side pays in a round.

Rerun:

```sh
PROBE_JSON=probe.json cargo test --locked --release --test a4_refund_probe -- --nocapture
```
