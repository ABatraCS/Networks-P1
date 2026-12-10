# Round 9 on-time transit buys with a $50 refund (11 sellers)

[user, 2026-12-09 ~20:55 CT] buy transit from these 11 at $0.50 on-time + $50 refund under 90%, cap $300, 1 round.
[claude] built and tested (`tests/a4_buy_r9_files.rs`, 3/3 pass on the built wasm).

## Terms (every file)

- JalebiStreet BUYS full transit from the seller; link `[JalebiStreet, <seller>, transit]`.
- $0.50 per Mb crossing between the two ASes, **either direction**, that arrives **on time** end to end. Late and lost Mb are free. No fixed fee.
- Refund: in a round where under 90% of the traffic **JalebiStreet hands to the seller** (our direction only, the readings separate it) arrives on time, the bill drops by $50. If that makes it negative, the seller pays JalebiStreet the difference. If we hand the seller no traffic, there is no refund.
- Cap $300 a round, whichever side pays. Term: 1 round (Round 9, the last).
- Rebuild: `CARGO_TARGET_DIR=examples/agreements/strict_buy/target cargo build --offline --locked --release --target wasm32-unknown-unknown --manifest-path examples/agreements/buy_r9/<name>/Cargo.toml` (the crate's `src/lib.rs` is the `.rs` here). The crates are gitignored; regenerate from the `.rs`.

"R8 would-have-billed" is the built wasm run on `runs/readings-wW-r8.csv` for that pair. Positive means we pay. **Caveat:** R8 traffic ran under **peering** (the seller sent only its customer cone), so under transit, R9 volumes and bills will likely be higher, up to the $300 cap.

## Click list (a person, before 22:00 CT), per file

For each file: **(1)** on the website, in that World → Agreements, offer the `.wasm` to the seller and attach the `.rs` as source, 1 round. Check the preview: parties JalebiStreet + seller, link "JalebiStreet buys transit from <seller>", cap $300, price $0.50, refund $50 under 0.90. **(2)** Wait until the website shows the file signed by both. **(3) Only then** end the old file(s) listed. **If it is still unsigned at 22:00, end nothing.**

Why the old files must end: the lowest-numbered file sets the pair's single label (a4-notes/transit-buy-options-r7.md §3). If a peer file remains, the pair stays "peer", so the seller sends only its customer cone and we would pay $0.50 for traffic that used to be free. In W2, if #434/#498 renew too, both files bill.

| World | Seller (AS) | File | wasm sha256 | R8 would-have-billed | After it is signed, end |
|---|---|---|---|---|---|
| W1 | Jumbo Comets (AS21) | `w1_jal_buys_from_jumbo_comets.{rs,wasm}` | `22970da5d713a29c8984fbf1b2d86eea0705e6b020eff5bc2101f651fbc65891` | $0.00 (no traffic in R8) | Withdraw our open offer **#2142** (Jumbo Comets buying from us at $0.75). |
| W1 | Claude 2 (AS9) | `w1_jal_buys_from_claude_2.{rs,wasm}` | `9e0d5418b5e8e4aea7dcfe90766d2da5f54e46f3838437b30f4558443a077e9f` | $86.04 (247.4 Mb, ours 99.1% on time) | Decline renewal of peering **#5**. |
| W1 | LAN Lords (AS10) | `w1_jal_buys_from_lan_lords.{rs,wasm}` | `dcb2329fb782a337226dd362cb3e037d107d792549fbf5d134dea96d7676e239` | $134.28 (351.3 Mb, ours 100% on time) | Decline peering **#1428**. |
| W2 | 123455 (AS19) | `w2_jal_buys_from_123455.{rs,wasm}` | `d25d9a3ec4ee5b6b08983f32c6192ae4d4c769e20081b03cc311029c541c9634` | $124.20 (258.3 Mb, ours 92.8% on time) | Decline renewal of **#434** ($0.85). |
| W2 | RedBull (AS14) | `w2_jal_buys_from_redbull.{rs,wasm}` | `484a247028ffc8e2bb3df3efa672b09fb9fdabfa4579b2f4a2c964eb78e355df` | $23.24 (47.4 Mb, all theirs; ours 0 Mb) | Decline renewal of **#498** ($0.85). |
| W3 | ~~Claude 2 (AS9)~~ **DROPPED [user] — do not offer; keep its old file** | `w3_jal_buys_from_claude_2.{rs,wasm}` | `85f038e0e69b159316e578c09a37bdec8aaae89c586c3651af41812f377abbec` | $15.36 (145.9 Mb, ours 89.3% on time: refund applied) | Decline peering **#166** AND **#625**. |
| W3 | ~~Anycast Badgers (AS10)~~ **DROPPED [user] — do not offer; keep its old file** | `w3_jal_buys_from_anycast_badgers.{rs,wasm}` | `069d18db33a8489c72600db3ac1fda29e31b59ca1abd6eb33c96a95d057e0001` | **−$6.08** (seller would pay us: 94.6 Mb, ours 89.0% on time) | Decline **#622**. |
| W3 | ~~Wi-Fighters (AS12)~~ **DROPPED [user] — do not offer; keep its old file** | `w3_jal_buys_from_wi_fighters.{rs,wasm}` | `a5640e65651f69d425811155e280ab2be93c59443da2db9c2b98e38a46e6d1ed` | $45.84 (97.5 Mb, ours 92.5% on time) | Decline **#627**. |
| W3 | ~~Network Champions (AS11)~~ **DROPPED [user] — do not offer; keep its old file** | `w3_jal_buys_from_network_champions.{rs,wasm}` | `2702b3023181d90255c9571d4c8b45126e0b68deb349c3ea616eb1bd21bd53be` | $23.88 (224.4 Mb, ours 55.1% on time: refund applied) | Decline **#629**. |
| W3 | spatulameow (AS19) | `w3_jal_buys_from_spatulameow.{rs,wasm}` | `6e0849ee80d0bec02aedeaab87e268d1dd8aa266b3dd56a6006e1bdbbb182c91` | $136.84 (294.1 Mb, ours 99.8% on time) | Decline peering **#632** AND cache-access **#1480** (labelled peer; ending it loses up to ~$90 cache income; joint cache bid #991 runs through R9 regardless). |
| W4 | Bmobile (AS10) | `w4_jal_buys_from_bmobile.{rs,wasm}` | `54470e2b3bbf604458d4fb62cf6bbd2e9d13070f05ea8fac04921c12f4ace5f2` | $30.88 (69.6 Mb, all theirs; ours 0 Mb) | Decline peering **#594** AND cache-access **#1653** (same caveat; joint bid #996 runs through R9 regardless). |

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
