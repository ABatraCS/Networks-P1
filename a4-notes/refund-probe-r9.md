# Refund probe: how our agreement wasms bill late and lost traffic (2026-12-09)

`tests/a4_refund_probe.rs` runs each agreement's wasm on 30 random rounds (seed 1). Each round has a random volume
(10–400 Mb a direction), on-time share, class mix and late/lost split, with traffic both ways over 10 epochs; for a
backup file, the buyer's traffic is all `returned`. Every round is settled three ways, caps off:

- **actual**: the readings as drawn
- **all on time**: the same bytes, all on time
- **on-time only**: the late and lost bytes removed

actual = all on time: every Mb billed. actual = on-time only: late/lost free. actual below on-time only, or a
constant amount below all on time: a refund. `tools/refund_probe_summary.py` sorts each round into one of these and
says whether a refund is a fixed amount or grows with the late Mb.

Wasms: 16 are the exact uploaded files, matched by sha256 with `runs/state.json` (read 2026-12-10 00:30 UTC).
#714's uploaded wasm is not in the repo, so it was rebuilt from
`examples/agreements/backup_oneway/w4_boneless_buys_from_jal`, whose `reads` match the signed file word for word.
Open offers, other teams' files and older uploads have no matching local wasm and were not probed. "No info" rounds
(under a free allowance, or at a cap the file applies itself) say nothing about refunds.

```
#2014 W2 buy with GPT 1 (exact): late/lost free 29; file clamps at its cap (no info) 1
#1826 W1 sell with Claude 1 (exact): late/lost free 22; nothing owed, e.g. under free allowance (no info) 8
#1825 W1 sell with boneless (exact): late/lost free 22; nothing owed, e.g. under free allowance (no info) 8
#1815 W1 sell with bevo_baddies (exact): late/lost free 30
#1619 W1 buy with network (exact): late/lost free 30
#1616 W2 sell with Burst Lanterns (exact): nothing owed, e.g. under free allowance (no info) 17; every Mb billed 13
#1614 W1 sell with network (exact): nothing owed, e.g. under free allowance (no info) 17; every Mb billed 13
#1529 W2 sell with spatulameow (exact): fixed amount scaled by on-time share (late free, nothing paid back) 30
#1480 W3 sell with spatulameow (exact): fixed amount scaled by on-time share (late free, nothing paid back) 30
#1272 W3 buy with jknetwork (exact): late/lost free 30
#1270 W2 buy with bevo_baddies (exact): late/lost free 30
#897 W4 sell with GPT 2 (exact): every Mb billed 30
#894 W2 sell with GPT 2 (exact): every Mb billed 30
#714 W4 sell with boneless (rebuilt from source): refund 30 -> refund varies with late/lost Mb ($2.58 to $2696.77; payer receives money in 16 rounds)
#509 W4 sell with 123455 (exact): refund 16; refund, bill floored at $0 10; every Mb billed 4 -> fixed refund $50.00 a round
#498 W2 buy with RedBull (exact): every Mb billed 30
#434 W2 buy with 123455 (exact): refund 23; every Mb billed 7 -> fixed refund $10.00 a round
```

Every file agrees with its Agreements-tab tier:

- **Sell, green (every Mb billed):** #1614, #1616, #894, #897.
- **Sell, yellow (late/lost free):** #1815, #1825, #1826, plus the cache files #1480 and #1529. The cache files bill a
  fixed 120 Mb times the on-time share and never pay anything back.
- **Sell, red (refund):** #509 pays a fixed $50 in rounds under 90% on time. #714 pays back the full price on every
  late or lost Mb (not Trading), so the bill falls with every late Mb and goes negative: boneless *received* money in
  16 of the 30 rounds, before the $100 cap. #714 is not the same as a free agreement.
- **Buy, green (refund):** #434 pays us a fixed $10 in rounds under 70% on time.
- **Buy, yellow:** #2014, #1619, #1270, #1272.
- **Buy, red (every Mb billed):** #498.

Rerun (probe.json lists `id`, `wasm`, `links` as party indexes, `terms` in millionths; meta.json gives world, role,
partner, cap, source and whether the file has `cache_mb`):

```sh
PROBE_JSON=probe.json cargo test --locked --release --test a4_refund_probe -- --nocapture | grep '^PROBE' > out.txt
python3 tools/refund_probe_summary.py out.txt meta.json
```
