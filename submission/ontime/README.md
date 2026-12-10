# Round 9 on-time replacements for our W2 buys

[claude, 2026-12-09 ~20:45 CT] Built to offer (person). Same seller, price and cap as the
file each replaces. The only change is that a Mb is billed only when it arrives on time end
to end, in either direction. Late and lost Mb are free, there is no fixed fee, and the term is
1 round. sha256 values are in `SHA256SUMS`. Rebuild with
`CARGO_TARGET_DIR=examples/agreements/strict_buy/target cargo build --offline --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/ontime/<name>/Cargo.toml`
(the crate's `src/lib.rs` is the `.rs` here).

W3 123455 #2021 is left alone [user]. It is in force Rounds 8–9 (2-round term), so it already
runs through R9. Declining its renewal would not stop it, and replacing it would need a
cancellation that both sides sign.

| File | Replaces | wasm sha256 |
|---|---|---|
| `w2_jal_buys_from_redbull_ontime.{rs,wasm}` | #498, RedBull AS14 | `3fb1b13ee3e32aa021a4250066fd1c29388ad73a0e4686cc549f1455447d3376` |
| `w2_jal_buys_from_123455_ontime.{rs,wasm}` | #434, 123455 AS19 | `f3f74d043093576ccc8e279c658f5925a0028f0e5405c4ffa8415995899dbde5` |

## Terms, old vs new

| | #498 (RedBull) | new RedBull file | #434 (123455) | new 123455 file |
|---|---|---|---|---|
| Price | $0.85 per Mb crossed, either way | $0.85 per **on-time** Mb, either way | $0.85 per Mb crossed, either way | $0.85 per **on-time** Mb, either way |
| Cap | $300 | $300 | $800 | $800 |
| Refund | none | none | $10 back below 70% on time | none (on-time billing supersedes it) |
| Term | 2 rounds, in force R3–R8, renewal not declined | 1 round | 1 round, in force R3–R8, renewal not declined | 1 round |

Status as of the last saved state (`runs/state.json`): neither old file runs in R9 unless it
renews. #498's next 2-round term would start at the R9 cutoff, and #434 renews for 1 round.
Declining the renewal before 22:00 CT therefore stops each of them.

## Bills on real readings (W2, we are AS29)

The "old" amounts are the old file's terms applied to `runs/readings-w2-rR.csv`, and they equal
`paid_to` in `runs/statement-w2-rR.json` to the cent. The "new" amounts are the built wasm run on
the same readings (`tests/a4_ontime_replacements.rs`).

| Round | RedBull Mb (on time) | #498 paid | new file | 123455 Mb (on time) | #434 paid | new file |
|---|---|---|---|---|---|---|
| R6 | 47.2 (99.5%) | $40.12 | $39.92 | 303.9 (96.0%) | $258.33 | $248.06 |
| R7 | 47.0 (97.8%) | $39.92 | $39.03 | 247.0 (95.5%) | $209.92 | $200.40 |
| R8 | 47.4 (98.0%) | $40.32 | $39.51 | 258.3 (96.2%) | $219.57 | $211.14 |

At past volumes this saves about $1 a round with RedBull and $8–10 a round with 123455. The
bigger point is protection: if either seller drops or delays our traffic in R9, that traffic
is not billed. The sellers give up the same amount, so they may not sign.

## Click list (a person, before 22:00 CT)

For each file, on the website, World 2 → Agreements:

1. **Offer** the file to the seller (RedBull for the RedBull file, 123455 for the 123455 file).
   Upload the `.wasm`, attach the `.rs` as source, World 2, 1 round. Check the preview: parties
   JalebiStreet + seller, link "JalebiStreet buys transit from <seller>", cap and price as above.
2. **Only after the website shows the new file signed by both:** decline the **renewal** of the
   old file (#498 or #434). That is enough, because both old files are in force only through R8.
3. If the seller has not signed by about 21:45, withdraw the offer and leave the old file to
   renew. Without the new file, the old one is still our route to that seller.

**Risk:** if the new file is signed and the old file's renewal is not declined, both bill in
R9. That roughly doubles the bill (about $80 instead of $40 with RedBull, $430 instead of $210
with 123455). If the old file's renewal is declined and the new file is never signed, we have
no agreement with that seller in R9, and no traffic flows to it.

## Switch

No change. `PAID_PROVIDERS` in `examples/a4_switch/src/policy_rules.rs` is keyed by AS, not
file number (AS29→AS19 and AS29→AS14, both `cost_micros: 850_000`), and the price per Mb is
unchanged. `signed.txt` lists buyers only, so it is not affected either.

## Sim

[claude] The counterfactual-sim results from commit b3f25b9 (`a4-notes/counterfactual-sim.md`,
"Round 9 buys", 6 seeds, paired, vs the old file renewing) used these exact terms. The
overlays `w2r9-buy-redbull-ontime.json` ($0.85 on-time both ways, cap $300, no allowance) and
`w2r9-buy-123-ontime.json` ($0.85 on-time both ways, cap $800, no allowance, no refund) match
the files, so no rerun was needed.

| Replacement | dU vs old file renewing, mean (sd) | No file | Plain peering |
|---|---|---|---|
| RedBull on-time | +$8.0 (5.1) | −$83 (12) | −$19 (9) |
| 123455 on-time | +$24.8 (7.9) | +$36 (21) | +$30 (19) |

The only thing that changes is the settlement. Value, Tier-1 fee and Jane Street are unchanged.
The sim overstates the late share compared with the real readings above (real gain: about $1
and $9), and its absolute dollars run 5–10% off.

The sim cannot model:

- other teams' unknown deals;
- other teams' programs;
- our own buyers' routing.

## Tests

`cargo test --offline --locked --release --features wasm --test a4_ontime_replacements -- --ignored --nocapture`
passes 3/3. It checks:

- the embedded world, parties, link direction (we buy), cap, 1 round, and price term, and that
  the file has no imports;
- that we are never paid;
- bill = $0.85 × on-time Mb in both directions, in every class;
- that late and lost Mb are free;
- empty and zero readings, and outages;
- the cap;
- 2,000 rows within the game's fuel limit;
- that on R6–R8 real readings the new file never bills more than the old one.
