# Backup transit: value, pricing, files and two blockers (2026-11-17)

Supersedes the rough "Ceiling on backup prices" section of
[insight.md](insight.md) where the two disagree. Numbers below are measured
from our Round 1–2 replays and statements, and from the kit storm
(`worlds/practice/failures/storm.toml`); none is from a live round with a
backup. A person checks every website number before clicking.

## TL;DR

- A backup is worth about **$67 a round** to us on average ($52 W1 to $73 W3),
  about **$150 in a round our pass is actually hit** (Calls counted at home
  pay only; Zoom q would add more).
- **Price per class**, not flat. A flat $2/Mb is above what Web/Video earn
  ($1/Mb), so a rational buyer stops sending them over the backup and we
  earn on only ~3 Mb. Our prices: Web $0.80, Video $0.80, Calls $20,
  Trading $5 per on-time Mb; seller pays the same back per late Mb.
- **Mutual backup between the same two teams does not work** (kit: one
  backup direction per pair). Per world: buy from one south-pass team, sell
  to the other.
- **Our switch bounces backup traffic as a seller** (and so does the
  starter): 2–51% on time. A one-line tie-break fix makes it 100%; it is
  committed (`1b53131`, section 4). **Do not sell backup until a person has
  uploaded the rebuilt switch.wasm and it passed the dry run.**
- Files for both directions with every south-pass team are built in
  [examples/agreements/backup_oneway/](../examples/agreements/backup_oneway/).

## 1. What a backup carries and what we lose without one

R25 / `src/a4/mod.rs` `offer`: the seller offers the buyer routes to the
**buyer's own blocks only**, for failover between the buyer's towns. So it
carries (a) traffic arriving from outside at the wrong hub for our far town
and (b) company ↔ far-town-home traffic. It does not carry our homes'
traffic to other ASes that would have crossed our crossing (~18 Mb/s more).

Without a backup, during a crossing/pass outage our switch drops Web, Video
and Trading at the first switch (`tier1.rs`, the only route left is the
Tier-1 default) and hairpins Calls through the Tier-1 ($3/Mb, mostly late).

Measured from replays W4 R1 and W1–W4 R2 (`tools/traffic/replay.py` export;
none of them had our crossing down), traffic a backup would carry:

| Class | Mb/s | Value to us per Mb | Share of value | Why |
|---|---|---|---|---|
| Web | 6.3 | $1.00 | 11% | $1 home |
| Video | 16.9 | $1.00 | 30% | $1 home |
| Calls | 0.8 | $35 per home Mb; $25 averaged | 36% | $35 home; about a third of carried Calls is our company site ↔ other teams' homes, which earns us home pay of $0 |
| Trading | 0.3 | ~$42 (±2×) | 22% | Jane Street q only; our JS q is 0.2–0.5, so it depends on others' q we cannot see |
| All | 24.3 | $2.30 blended | | |

Not counted (upside): lost Zoom q on Calls plus the $3/Mb Tier-1 hairpin our
switch pays for Calls during an outage, together about $20 per Calls Mb; and
Amazon/Netflix q, about $0.16/Mb on Web/Video. Jane Street value per Mb =
contract × 3/(8q) (marginal share at symmetric q) ÷ company Mb per round.

Failure rate from Round 3 (`Round-3-update-agent-pickup.md` §1): 6–7 of 16
passes down 2.7 s, each in a different sector, plus one lone crossing 3 s.
Expected crossing-down time ≈ 6.5/16 × 2.7 + 1/32 × 3 ≈ **1.19 s of a 10 s
round**.

| World | Expected Mb carried / round | Break-even / round | Max per-Mb only | Max fixed fee only |
|---|---|---|---|---|
| W1 | 22 | $52 | $2.32 | $52 |
| W2 | 36 | $71 | $2.01 | $71 |
| W3 | 28 | $73 | $2.66 | $73 |
| W4 | 30 | $69 | $2.31 | $69 |

From one or two replays per world: treat as ±20%.

## 2. Kit storm test (AS 3's pass down 1.3–4.0 s, all of sector 0 peered)

| Run | AS 3 (buyer) | AS 1 (seller) | Backup Mb on time |
|---|---|---|---|
| no backup | baseline | baseline | – |
| our current switch as seller | traffic bounced | – | Web 4%, Video 2%, Calls 51% |
| tie-break fix as seller | value +$136, pays $81, **net +$61** | +$81, own company share −$32, **net +$48** | **100%** (Web 5.4, Video 19.7, Calls 3.0 Mb) |
| starter as seller | refund: **seller pays buyer $81** | – | Web 4%, Video 2%, Calls 7% |

Seller's company share falls because company income is split q²-wise within
the sector: backing up a sector-mate raises their q and lowers ours. **About
$32 per hit carried is our selling floor**; Burst Lanterns' file #671
($1 + $0.10/Mb, about $4 per hit) is below it.

Reproduce: copy `worlds/practice/full.toml`, set AS 1 and AS 3 to our
switch, add peer agreements between all of AS 1–4 (program
`examples/agreements/peering`), add the backup as an `[[a4.agreement]]`, run
`competitive_net_sim run-a4 <world> --failures failures/storm.toml
--agreements-json out.json --readings-dir readings/`.

## 3. Blocker 1: one backup direction per pair (kit)

`spec.backup(x, y)` (`src/a4/mod.rs:351`) returns the **first** backup link
between x and y in either direction, over all agreements' links flattened
(`src/a4/mod.rs:329`). With links `[[1,3,backup],[3,1,backup]]`, both ASes see
AS 1 as the buyer; the second link is ignored. Two separate files fail the
same way. Unverified whether the live game shares this; a person can ask on
Ed (R30 bug report window).

Consequence: in each world buy from one south-pass team and sell to the
other. Upload only one direction per team.

## 4. Blocker 2: our seller-side exit choice bounces backup traffic

`exit_rank` (`examples/a4_switch/src/lib.rs:62`) = internal hops + neighbour
MED. Blocks sit at the hubs, so MED is 0/1 and both exits often tie; ties go
to the lower switch id (the west hub). For half the directions the seller
hands the buyer's traffic straight back to the town it came from, and it
ping-pongs. The ping-pong also shows up as `returned` traffic in **both**
directions in the readings.

Fix applied in `1b53131` ([user] decision, 2026-11-17):

```rust
Some(2 * (inside as u64 + r.med as u64) + (r.med > 0) as u64)
```

Ties now go to the exit nearer the destination (lower MED). Side effect: on
any tie for sector-peer traffic we now carry it over our crossing rather
than hand it off at the near IXP. Regression test:
`tied_exits_go_to_the_lower_med_not_the_lower_switch_id` (fails on the old
rule). `make test` passes; `make test-realistic` passes except
`a4_diary_volume` calls sampling, which fails identically on the old wasm.

Measured utility change, new minus old, kit sim, one seed, loads
0.5 / 1 / 1.5 / 2 / 2.5 (our program on the listed ASes, starter elsewhere):

| Scenario | AS | Change ($) |
|---|---|---|
| practice, healthy | 1 | 0 at every load |
| full, healthy | 1 | 0 at every load |
| practice, peers 1-3 and 1-4, landslide | 1 | -7 / -5 / -5 / -4 / -9 |
| practice, AS 1 buys backup from AS 3, landslide | 1 | +66 / +94 / +144 / +199 / +241 |
| | 3 | +30 / +30 / +59 / +63 / +64 |
| full + storm, sector 0 peered | 1 | +47 / +38 / +38 / +38 / +38 |
| | 3 | -3 / +9 / +20 / +38 / +50 |
| full + storm, sector 0 peered, AS 3 buys backup from AS 1 | 1 | +26 / +22 / +24 / +26 / +29 |
| | 3 | +41 / +89 / +127 / +190 / +246 |

At load 1 in the storm with backup: AS 1 $1732 -> $1754, AS 3 (the buyer)
$1658 -> $1748. The only loss is the peered landslide case, under $10 (about
0.3%). A person still uploads `submission/switch.wasm` and checks the dry run.

## 5. The files

[examples/agreements/backup_oneway/](../examples/agreements/backup_oneway/):
`settle.rs.in` is the template; `w<N>_jal_buys_from_<team>` and
`w<N>_<team>_buys_from_jal` are the 16 instances. Build:

```sh
cd examples/agreements/backup_oneway
export CARGO_TARGET_DIR=$PWD/target
for d in w*/; do (cd $d && cargo build --release --target wasm32-unknown-unknown); done
# -> target/wasm32-unknown-unknown/release/backup_<dir>.wasm
```

Terms: per on-time Mb of the buyer's own returned traffic, Web $0.80,
Video $0.80, Calls $20, Trading $5; the seller pays the same price back per
late Mb; no standby fee; cap $200; 3 rounds. The eight files chosen for Round
3 differ: 1 round, and lower prices where we buy (§7). The per-late-Mb refund replaces a
flat $60 refund, which a buyer could trip with a few late Mb of its own.
Settlement checked in the kit for both a delivering seller (+$80.90 to
seller) and a bouncing starter seller (−$80.58, seller pays).

Upload order:
- `jal_buys_from_<team>`: safe now (our switch works as a buyer).
- `<team>_buys_from_jal`: only after the tie-break fix is uploaded and passes.

## 6. Who (read API, as of 2026-11-17 06:09 UTC)

We are slot 0 (north pass) in every world; second cable installed in all
four. Only the south pass (slots 2–3) can back us up or buy from us.

| World | Us | South pass | Our pass-mate (competing seller) |
|---|---|---|---|
| W1 | AS5, sector 1 | Stray Lanterns (AS7), network (AS8) | Bmobile |
| W2 | AS29, sector 7 | Burst Lanterns (AS31), bevo_baddies (AS32) | Anycast Badgers |
| W3 | AS13, sector 3 | jknetwork (AS15), Stray Otters (AS16) | Net_doesnt_work |
| W4 | AS13, sector 3 | Anycast Owls (AS15), boneless (AS16) | Lucky Comets |

### Weaker and stronger south-pass neighbours

From the website's Teams page (Standings after Round 2 of 9), saved by hand.
World score is the sum of R1 and R2, so par is 200. Our season total is 544
(#7).

| World | Stronger (world score, season rank) | Weaker (world score, season rank) | Us | Pass-mate |
|---|---|---|---|---|
| W1 | network (143, #14) | Stray Lanterns (103, #17) | 133 | Bmobile 131 |
| W2 | bevo_baddies (146, #4) | Burst Lanterns (107, #11) | 131 | Anycast Badgers 26 |
| W3 | Stray Otters (123, #12) | jknetwork (99, #13) | 116 | Net_doesnt_work −30 |
| W4 | Anycast Owls (140, #16) | boneless (83, #18) | 165 | Lucky Comets 110 |

Caveats:
- The score is a hint about switch quality, not a failover measurement. We
  saw no crossing failures in R2, so no team's failover has been tested.
- A seller's quality sets what a backup is worth to the buyer: in the kit,
  +$53 a hit with our switch as seller, +$11 with the starter (§2 and
  `INSIGHTS.md`).
- Our cost as seller to a weak buyer versus a strong one is not measured.
- Selling to a close rival also raises their score: bevo_baddies is #4
  (573), 29 points ahead of us.

Open: W2 file #671, Burst Lanterns buys backup from us at $1 + $0.10 per
on-time Mb, cap $40, 1 round; they signed. Do not sign (below our floor).
Proposed split in W2: Burst Lanterns buys from us, we buy from bevo_baddies.

Cutoff: Round 3 is Tue Nov 17 **22:00 CT** (2026-11-18 04:00 UTC), confirmed
by the team on the website; `rules.json`'s 10:00 is out of date.

## 7. Round 3 offers to send (2026-11-17)

Replaces the messages in §7a, which explain our kit tests, values and the
starter warning. These say only what the file says. A person posts each file
and sends each message by hand.

### Files

Built to `examples/agreements/backup_oneway/target/wasm32-unknown-unknown/release/backup_<dir>.wasm`.
All eight: per on-time Mb, no standby fee, seller pays the same price back
per Mb that is late or lost, **1 round**, renews. Buy files: cap $200.
Sell files: cap $100, and no refund on Trading (its 30 ms target may make a
detour late). Attach each file's `src/lib.rs` with the upload.

| World | We buy from (upload now) | We sell to (upload only after the tie-break fix passes its dry run) |
|---|---|---|
| W1 | `w1_jal_buys_from_network` | `w1_stray_lanterns_buys_from_jal` |
| W2 | `w2_jal_buys_from_bevo_baddies` | `w2_burst_lanterns_buys_from_jal` |
| W3 | `w3_jal_buys_from_stray_otters` | `w3_jknetwork_buys_from_jal` |
| W4 | `w4_jal_buys_from_anycast_owls` | `w4_boneless_buys_from_jal` |

| Direction | Web | Video | Calls | Trading |
|---|---|---|---|---|
| We buy | $0.50 | $0.50 | $10 | $3 |
| We buy, W3 (Stray Otters, raised 2026-11-17) | $0.60 | $0.60 | $15 | $4 |
| We sell | $0.80 | $0.80 | $20 | $5 |

### What not to say

- No kit results, value estimates, or "worth it to you" numbers. Per-Mb
  comparisons with public home prices (rules.json) are fine.
- No company-share reasoning, no failure-rate estimates.
- Nothing about one direction per pair, or our deal with their pass-mate.
- No warning about the starter bouncing backup traffic.
- If asked why one direction only: "We're keeping it to one direction per
  team for now."

### Internal limits (do not share)

- Buy: up to $0.80 / $0.80 / $20 / $5 without re-checking (§1 break-even is
  about $52–73 a round).
- Sell: not below $0.50 / $0.50 / $10 / $3. At the §2 kit hit (Web+Video
  25.1 Mb, Calls 3.0 Mb) that is about $43 per hit, against the ~$32 floor.
- The Ledger is public (R1), so every team can see both price sets once
  signed.

### Messages

**Sellers to us: network (W1), bevo_baddies (W2), Stray Otters (W3), Anycast
Owls (W4)**

> Hi <team>, JalebiStreet here. We'd like to buy backup transit from you in
> World <N>, starting Round 3. No standby fee: you're paid only in a round
> you actually carry our traffic between our two towns, per Mb that arrives
> on time (Web and Video $0.50, Calls $10, Trading $3). Mb that arrive late
> or are lost are paid back at the same price. Capped at $200 a round, one round, renewing unless
> either side declines. We'll post the file for you to sign.

**Buyers from us: Stray Lanterns (W1), jknetwork (W3), boneless (W4)**

Every claim below is a public rule or is in the file. No kit numbers.

The warm versions to send are in each sell folder's `MESSAGE.md`
(`examples/agreements/backup_oneway/w*_buys_from_jal/`).

> Hi <team>, JalebiStreet here. Round 3 failures are heavier, and when your
> pass goes down, traffic between your two towns either pays the Tier-1
> $1.50/Mb each way or misses its target and earns nothing. We're on the
> other pass of your sector, so we're offering you backup transit in World
> <N>:
>
> - No standby fee. A round your pass is fine costs you nothing.
> - You pay only for traffic we deliver on time: Web and Video $0.80/Mb,
>   Calls $20, Trading $5. Your homes pay you $1 per on-time Web or Video Mb
>   and $35 per Calls Mb, so we charge less than your homes pay for the
>   same traffic.
> - Web, Video or Calls we carry that arrives late or is lost, we pay you
>   back at the same price.
> - At most $100 a round, one round, renewing unless either side declines.
>
> You only pay when it's working for you. The file's posted with its source
> attached; happy to answer questions.

**Burst Lanterns (W2), reply to #671**

> Hi Burst Lanterns, thanks for #671. $1 plus $0.10/Mb doesn't work for us,
> so we've posted a counter that only costs you when it pays you:
>
> - No standby fee. A round your pass is fine costs you nothing.
> - You pay only for traffic we deliver on time: Web and Video $0.80/Mb,
>   Calls $20, Trading $5. Your homes pay you $1 per on-time Web or Video Mb
>   and $35 per Calls Mb, so we charge less than your homes pay for the
>   same traffic.
> - Web, Video or Calls we carry that arrives late or is lost, we pay you
>   back at the same price.
> - At most $100 a round, one round, renewing unless either side declines.
>
> Could you decline #671 once you've seen it?

**If asked "how much will we make?"**

> Depends on how often your pass fails and how much you send between your
> towns, which you can see in your own statements better than we can. You
> only ever pay for traffic that arrived on time, and for Web, Video and
> Calls at less than your homes pay for it.

## 7a. Earlier messages (superseded by §7)

**W1, W3, W4, both south-pass teams** (replaces the earlier "mutual" pitch):

> Hi, JalebiStreet here, with an update on the backup idea.
>
> We tested it in the kit, and a two-way backup between the same two teams
> doesn't work. The game only uses one direction per pair: either we back
> you up, or you back us up, not both. So we'll do one direction with you
> and the other with your pass-mate.
>
> How a backup helps: when your pass goes down, your two towns can't reach
> each other for about 3 seconds. Anything that has to cross gets dropped or
> sent the long way round through the Tier-1, which costs you money and
> usually arrives late. With a backup, that traffic goes around through the
> other team's network instead and still arrives on time.
>
> What it costs: nothing in a round where your pass is fine. When it does go
> down, you pay only for traffic that actually got through on time: $0.80
> per Mb for Web and Video, $20 for Calls, $5 for Trading. Each of those is
> less than the Mb earns you, so it always pays to send everything. If any
> of it arrives late, the seller pays you the same price back for that Mb.
> At most $200 in a round, for 3 rounds.
>
> One warning from our tests: a team running the starter switch program
> sends backup traffic straight back to where it came from, so almost none
> of it arrives on time. If you sell backup with the starter, you'd end up
> paying the refund. Check how your switch picks its exit before selling to
> anyone.
>
> Let us know which direction you'd prefer, and we'll post the file for you
> to sign.

**W2, Burst Lanterns** (reply to file #671):

> Hi Burst Lanterns, thanks for sending the backup file.
>
> We can't do it at $1 plus $0.10 per Mb. Carrying your traffic while your
> pass is down actually costs us money: company payments are split between
> the four teams in our sector, so when your deliveries improve, our share
> goes down by about $30 every time we carry you. Your offer pays us about
> $4 for that.
>
> Here's what we'd offer instead. No standby fee: you pay nothing in a round
> where your pass is fine. When we do carry your traffic, you pay only for
> what arrives on time: $0.80 per Mb for Web and Video, $20 for Calls, $5
> for Trading. If any of it arrives late, we pay you the same price back.
>
> In our kit test, a pass going down was worth about $135 to you, and you'd
> have paid us about $80. You come out ahead, and we're covered. At most
> $200 in a round, for 3 rounds.
>
> We'll post the file shortly. Could you decline your current one once
> you've seen ours?

**W2, bevo_baddies:**

> Hi bevo_baddies, JalebiStreet here, with an update on the backup idea.
>
> It turns out a two-way backup between the same two teams doesn't work in
> the game: only one direction counts per pair. Burst Lanterns is buying
> backup from us, so we'd like to buy backup from you.
>
> What that means for you: when our pass goes down, our traffic between our
> two towns goes through your network for those few seconds. You get paid
> for every Mb that arrives on time: $0.80 for Web and Video, $20 for Calls,
> $5 for Trading. In a round where our pass is fine, nothing happens and
> nobody pays. If some of it arrives late, you pay us the same price back
> for that Mb. At most $200 in a round, for 3 rounds.
>
> One thing to check first: the starter switch program sends backup traffic
> straight back to where it came from, so it arrives late and you'd be
> paying refunds. If you've changed how your switch picks its exit, you
> should be fine.
>
> If you're in, we'll post the file for you to sign.

## 8. Open decisions

1. Apply the tie-break fix (with tests and practice runs), then upload.
2. Confirm the Round 3 cutoff time on the website.
3. Keep or drop the "starter sends backup traffic back" warning in the messages.
4. Optionally report the one-direction-per-pair behaviour on Ed.
