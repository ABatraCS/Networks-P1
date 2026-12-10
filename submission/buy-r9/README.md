# Round 9 on-time transit buys with a per-Mb refund (7 sellers)

[user, 2026-12-09 ~20:55 CT] buy transit from these 11 at $0.50 on-time + $50 refund under 90%, cap $300, 1 round.
[user, ~21:05 CT] refund changed: $0.50 back for every Mb of ours that is late or lost (no 90% threshold, no flat $50). [user] dropped W3 Claude 2, Anycast Badgers, Wi-Fighters, Network Champions (files moved to `dropped/`, old $50 version).
[claude] rebuilt and tested (`tests/a4_buy_r9_files.rs`, 3/3 pass on the built wasm).

## Terms (every file)

- JalebiStreet BUYS full transit from the seller; link `[JalebiStreet, <seller>, transit]`.
- $0.50 per Mb crossing between the two ASes, **either direction**, that arrives **on time** end to end. Late and lost Mb are free. No fixed fee.
- Refund: the seller pays back **$0.50 for every Mb JalebiStreet hands it that arrives late or is lost** (our direction only; the readings separate it). If that exceeds the bill, the seller pays JalebiStreet the difference.
- Cap $300 a round, whichever side pays. Term: 1 round (Round 9, the last).
- Rebuild: `CARGO_TARGET_DIR=examples/agreements/strict_buy/target cargo build --offline --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/buy_r9/<name>/Cargo.toml` (the crate's `src/lib.rs` is the `.rs` here). The crates are gitignored; regenerate from the `.rs`.

"R8 would-have-billed" is the built wasm run on `runs/readings-wW-r8.csv` for that pair. Positive means we pay. **Caveat:** R8 traffic ran under **peering** (the seller sent only its customer cone), so under transit, R9 volumes and bills will likely be higher, up to the $300 cap.

## Click list (a person, before 22:00 CT), per file

For each file: **(1)** on the website, in that World → Agreements, offer the `.wasm` to the seller and attach the `.rs` as source, 1 round. Check the preview: parties JalebiStreet + seller, link "JalebiStreet buys transit from <seller>", cap $300, price $0.50, refund $50 under 0.90. **(2)** Wait until the website shows the file signed by both. **(3) Only then** end the old file(s) listed. **If it is still unsigned at 22:00, end nothing.**

Why the old files must end: the lowest-numbered file sets the pair's single label (a4-notes/transit-buy-options-r7.md §3). If a peer file remains, the pair stays "peer", so the seller sends only its customer cone and we would pay $0.50 for traffic that used to be free. In W2, if #434/#498 renew too, both files bill.

| World | Seller (AS) | File | wasm sha256 | R8 would-have-billed | After it is signed, end |
|---|---|---|---|---|---|
| W1 | Jumbo Comets (AS21) | `w1_jal_buys_from_jumbo_comets.{rs,wasm}` | `da37e82c1f005e5d4e5216a81efe6b60abad3a372e90975ab0e3d25bb92ea3dc` | $0.00 (no traffic in R8) | Withdraw our open offer **#2142** (Jumbo Comets buying from us at $0.75). |
| W1 | Claude 2 (AS9) | `w1_jal_buys_from_claude_2.{rs,wasm}` | `4013a1dab1c791395a98fb305dec12f639d224fab3225c0e40cd7b52dff7e310` | $85.64 (247.4 Mb, ours 99.1% on time) | Decline renewal of peering **#5**. |
| W1 | LAN Lords (AS10) | `w1_jal_buys_from_lan_lords.{rs,wasm}` | `9a3fbb3a69b0f62831108b6a5e36e84c6629681ed0c8b927ab85b95ef9a733d0` | $134.28 (351.3 Mb, ours 100% on time) | Decline peering **#1428**. |
| W2 | 123455 (AS19) | `w2_jal_buys_from_123455.{rs,wasm}` | `40aa58ba56e9752602959000370302e18c0d2850214ea0c080b9414456d2b9a6` | $121.56 (258.3 Mb, ours 92.8% on time) | Decline renewal of **#434** ($0.85). |
| W2 | RedBull (AS14) | `w2_jal_buys_from_redbull.{rs,wasm}` | `e354e1365e49d39a13d85536306cc686833ad50874650ae060122eace968d9cc` | $23.24 (47.4 Mb, all theirs; ours 0 Mb) | Decline renewal of **#498** ($0.85). |
| W3 | spatulameow (AS19) | `w3_jal_buys_from_spatulameow.{rs,wasm}` | `939bebb5d6eb778e04bbf762eab6ad71b4a836276e00662c5ee63871495e6c03` | $136.60 (294.1 Mb, ours 99.8% on time) | Decline peering **#632** AND cache-access **#1480** (labelled peer; ending it loses up to ~$90 cache income; joint cache bid #991 runs through R9 regardless). |
| W4 | Bmobile (AS10) | `w4_jal_buys_from_bmobile.{rs,wasm}` | `a766baa94a7d15034279e5a4969a40a92b17de60725aab8f1bedb4c28e817f47` | $30.88 (69.6 Mb, all theirs; ours 0 Mb) | Decline peering **#594** AND cache-access **#1653** (same caveat; joint bid #996 runs through R9 regardless). |

W3 Claude 2, Anycast Badgers, Wi-Fighters, Network Champions: dropped [user] (overlap; keep their old files #166, #625, #622, #627, #629).

W3 123455 (#2021) is intentionally skipped: it runs through R9.

## Switch (NOT changed here; this is a separate decision)

Every seller that signs needs a `PAID_PROVIDERS` row in `examples/a4_switch/src/policy_rules.rs` at `cost_micros: 500_000`. Without one, its routes are never resold to our buyers and it ranks as an ordinary provider. The rows to add or change:

```rust
// W1 (our AS5)
PaidProvider { our_as: 5,  neighbour: 21, cost_micros: 500_000, local_only: false, never_resold: false }, // Jumbo Comets
PaidProvider { our_as: 5,  neighbour: 9,  cost_micros: 500_000, local_only: false, never_resold: false }, // Claude 2
PaidProvider { our_as: 5,  neighbour: 10, cost_micros: 500_000, local_only: false, never_resold: false }, // LAN Lords
// W2 (our AS29): CHANGE the existing rows (29,19) and (29,14) from 850_000 to 500_000 (keep local_only / never_resold as they are)
// W3 (our AS13)
PaidProvider { our_as: 13, neighbour: 9,  cost_micros: 500_000, local_only: false, never_resold: false }, // Claude 2
PaidProvider { our_as: 13, neighbour: 10, cost_micros: 500_000, local_only: false, never_resold: false }, // Anycast Badgers (also W4 Bmobile)
PaidProvider { our_as: 13, neighbour: 12, cost_micros: 500_000, local_only: false, never_resold: false }, // Wi-Fighters
PaidProvider { our_as: 13, neighbour: 11, cost_micros: 500_000, local_only: false, never_resold: false }, // Network Champions
PaidProvider { our_as: 13, neighbour: 19, cost_micros: 500_000, local_only: false, never_resold: false }, // spatulameow
```

**Seat-collision caveat:** the rows are keyed by seat, not world. Our seat is AS13 in both W3 and W4. (13,10) fits both W3 Anycast Badgers and W4 Bmobile, which is fine at the same price. But (13,9), (13,11), (13,12) and (13,19) would also apply in W4, to GPT 2, Network Champions, Stray Otters and 123455, which are W4 neighbours we do not buy from at $0.50. Check how `policy::announce` treats a PaidProvider row for a neighbour that is not actually a provider before adding them.
`LAST_RESORT_PROVIDERS` has (29,14) for RedBull. At $0.50, RedBull costs less than GPT 1 ($0.65), so decide whether to keep it last.
