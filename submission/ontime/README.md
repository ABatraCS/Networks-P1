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

### Blackholing scenarios (R9 meta) [claude, 2026-12-09 ~20:52 CT]

In R9, race control allows dumping, blackholing and throttling, so a seller may drop our
traffic. Setup: `assumptions/w2-r9.json`, `storm` failures, seeds 1–6, paired, with the old
file renewing as the baseline and the on-time file as the variant. The seller runs one of
three programs:

- (a) normal: the starter;
- (b) half: it drops every other packet that JalebiStreet hands it, all classes
  (`variants/w2r9-starter-drops-half-of-jal.patch`, `wasm/starter-drops-half-of-jal.wasm`);
- (c) all: it blackholes everything we hand it (`...-drops-all-...`).

The drop happens after the meter, so the old file bills those Mb and the on-time file does
not. Assumption files: `assumptions/w2-r9-as{14,19}-drops-{half,all}.json`. Output:
`target/cfsim-runs/w2r9-ot-*.{txt,json}`.

In the tables:

- **dU** is the on-time file minus the old file, our utility, mean (sd) over 6 seeds;
- **bill** is the sim's mean settlement to the seller in R9;
- **value lost** is our value under that seller behaviour minus the normal case, with the old
  file. It is the same with either file, because routes do not change.

123455 AS19 (#434 vs on-time file):

| Seller | dU | per seed | #434 bill | new bill | value lost |
|---|---|---|---|---|---|
| normal | **+$24.8** (8.7) | 37, 15, 16, 31, 27, 23 | $252 | $227 | — |
| drops half | **+$58.4** (4.9) | 67, 58, 56, 60, 53, 58 | $252 | $193 | −$23 (4) |
| blackholes | **+$81.8** (7.2) | 85, 89, 87, 80, 69, 82 | $242 (the $10 refund fires) | $160 | −$45 (9) |

RedBull AS14 (#498 vs on-time file), our R8 switch (`df641b92`, RedBull is a last-resort
provider):

| Seller | dU | per seed | #498 bill | new bill | value lost |
|---|---|---|---|---|---|
| normal | **+$8.0** (5.6) | 3, 6, 2, 12, 9, 16 | $132 | $124 | — |
| drops half | **+$28.2** (3.7) | 25, 26, 24, 31, 29, 34 | $132 | $104 | −$35 (5) |
| blackholes | **+$48.2** (1.6) | 48, 47, 47, 48, 49, 51 | $132 | $84 | −$71 (8) |

RedBull AS14 with RedBull un-demoted. This is a variant of our switch with `(29, 14)` removed
from `LAST_RESORT_PROVIDERS` (`variants/w2r9-redbull-undemoted.patch`,
`wasm/r9-switch-redbull-undemoted.wasm`). Rebuilding the unchanged switch from HEAD gives
sha256 `df641b92…`, the R8 upload, so the base build is the same program. With a normal
RedBull, un-demoting changes our utility by +$4.7 (sd 9.6), which is noise.

| Seller | dU | per seed | #498 bill | new bill | value lost |
|---|---|---|---|---|---|
| normal | **+$12.2** (5.0) | 7, 11, 7, 18, 13, 18 | $182 | $170 | — |
| drops half | **+$55.2** (1.5) | 54, 55, 54, 58, 55, 56 | $182 | $127 | −$79 (7) |
| blackholes | **+$98.5** (2.5) | 101, 100, 101, 96, 98, 95 | $182 | $84 | −$165 (11) |

Reading the results:

- In every scenario and seed, the on-time file is at least as good as the old file.
- The gain grows with how much the seller drops: up to about +$82 with 123455 and +$48 to
  +$98 with RedBull, depending on how much traffic our switch hands RedBull.
- The on-time file recovers only the bill. The value lost to dropped traffic (−$23 to −$165)
  stays lost. Only routing around the seller would recover it, and that is a switch change,
  not part of this file.
- The sim's RedBull volume is about 3x real (sim bill $132 against a real R6–R8 bill of about
  $40 a round), so scale the RedBull dollars down by roughly 3x. The sim's 123455 bill ($252)
  is close to the real one ($210–258).
- In R8 our switch handed RedBull little of our traffic, so with RedBull our exposure is
  mostly what RedBull sends us (billed by #498 as it crosses, by the new file only when on
  time).
- Not modelled: the sellers' real programs and deals, and other teams' unknown deals.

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
