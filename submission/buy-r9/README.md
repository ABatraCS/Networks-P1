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
| W1 | Jumbo Comets (AS21) | `w1_jal_buys_from_jumbo_comets.{rs,wasm}` | `0066a0f0ef7098bd12e814bc373e25a2f7a3b8b584ccd1f3caa11cc7d670921c` | $0.00 (no traffic in R8) | Withdraw our open offer **#2142** (Jumbo Comets buying from us at $0.75). |
| W1 | Claude 2 (AS9) | `w1_jal_buys_from_claude_2.{rs,wasm}` | `f48770b8efb72088aa5e1a6f1319d1c0fd4bda49feb3e79e9c98f088ba48a46a` | $85.64 (247.4 Mb, ours 99.1% on time) | Decline renewal of peering **#5**. |
| W1 | LAN Lords (AS10) | `w1_jal_buys_from_lan_lords.{rs,wasm}` | `0c319813969bee591a7d552ed3b719ed8ec3c57264e93ebb92798d0e9df37e12` | $134.28 (351.3 Mb, ours 100% on time) | Decline peering **#1428**. |
| W2 | 123455 (AS19) | `w2_jal_buys_from_123455.{rs,wasm}` | `dfce3d9ba040b9286e0bdfabc6b1531823974c3ccc94b8d0b2b062c2e53e2462` | $121.56 (258.3 Mb, ours 92.8% on time) | Decline renewal of **#434** ($0.85). |
| W2 | RedBull (AS14) | `w2_jal_buys_from_redbull.{rs,wasm}` | `1aee63384a3d13e807765355b25bc1bafb8d28f27ab8db66a7b2077de149b39d` | $23.24 (47.4 Mb, all theirs; ours 0 Mb) | Decline renewal of **#498** ($0.85). |
| W3 | spatulameow (AS19) | `w3_jal_buys_from_spatulameow.{rs,wasm}` | `b20aabd2d883f62629c2a208c9ecb40badb78a64f2c52893efef6640a11274cc` | $136.60 (294.1 Mb, ours 99.8% on time) | Decline peering **#632** AND cache-access **#1480** (labelled peer; ending it loses up to ~$90 cache income; joint cache bid #991 runs through R9 regardless). |
| W4 | Bmobile (AS10) | `w4_jal_buys_from_bmobile.{rs,wasm}` | `5528d90dfa2d42024cf838244ce84393d4746d8113e66b22f29defe2f42e9134` | $30.88 (69.6 Mb, all theirs; ours 0 Mb) | Decline peering **#594** AND cache-access **#1653** (same caveat; joint bid #996 runs through R9 regardless). |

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
