# Backup transit: value, pricing, files and two blockers (2026-11-17)

Supersedes the rough "Ceiling on backup prices" section of
[insight.md](insight.md) where the two disagree. Numbers below are measured
from our Round 1–2 replays and statements, and from the kit storm
(`worlds/practice/failures/storm.toml`); none is from a live round with a
backup. A person checks every website number before clicking.

## TL;DR

- A backup is worth about **$86 a round** to us on average ($64 W1 to $101 W3),
  about **$195 in a round our pass is actually hit**.
- **Price per class**, not flat. A flat $2/Mb is above what Web/Video earn
  ($1/Mb), so a rational buyer stops sending them over the backup and we
  earn on only ~3 Mb. Our prices: Web $0.80, Video $0.80, Calls $20,
  Trading $5 per on-time Mb; seller pays the same back per late Mb.
- **Mutual backup between the same two teams does not work** (kit: one
  backup direction per pair). Per world: buy from one south-pass team, sell
  to the other.
- **Our switch bounces backup traffic as a seller** (and so does the
  starter): 2–51% on time. A one-line tie-break fix makes it 100%. **Do not
  sell backup until that fix is deployed.**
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
| Web | 6.3 | $1.00 | 9% | $1 home |
| Video | 16.9 | $1.00 | 24% | $1 home |
| Calls | 0.8 | $45 | 50% | $35 home + Zoom q + $3 Tier-1 hairpin avoided |
| Trading | 0.3 | ~$42 (±2×) | 17% | Jane Street q only; our JS q is 0.2–0.5, so it depends on others' q we cannot see |
| All | 24.3 | $2.95 blended | | |

Company value per Mb = contract × 3/(8q) (marginal share at symmetric q) ÷
company Mb per round. Counted for Zoom and Jane Street only; Amazon and
Netflix q add about $0.16/Mb to Web/Video and are ignored as negligible.

Failure rate from Round 3 (`Round-3-update-agent-pickup.md` §1): 6–7 of 16
passes down 2.7 s, each in a different sector, plus one lone crossing 3 s.
Expected crossing-down time ≈ 6.5/16 × 2.7 + 1/32 × 3 ≈ **1.19 s of a 10 s
round**.

| World | Expected Mb carried / round | Break-even / round | Max per-Mb only | Max fixed fee only |
|---|---|---|---|---|
| W1 | 22 | $64 | $2.90 | $64 |
| W2 | 36 | $90 | $2.54 | $90 |
| W3 | 28 | $101 | $3.67 | $101 |
| W4 | 30 | $86 | $2.89 | $86 |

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

Tested fix (not committed; team decision):

```rust
Some(2 * (inside as u64 + r.med as u64) + (r.med > 0) as u64)
```

Ties now go to the exit nearer the destination (lower MED). Side effect: on
any tie for sector-peer traffic we now carry it over our crossing rather
than hand it off at the near IXP. In the storm run without a backup this
also raised utility (AS 1 +$38, AS 3 +$10), one seed only. Before deploying:
`make test`, a regression test for the tied-MED case, five-load practice
runs, then a person uploads it and checks the dry run.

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
late Mb; no standby fee; cap $200; 3 rounds. The per-late-Mb refund replaces a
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

Cutoff: `rules.json` says Round 3 is Tue Nov 17 10:00 CT; the API said
2026-11-18 04:00 UTC (22:00 CT). Check on the website; plan to the earlier.

## 7. Messages (a person sends them by hand)

**W1, W3, W4, both south-pass teams** (corrects the earlier "mutual" pitch):

> Update from JalebiStreet on backup: we tested it in the kit and a mutual
> backup between the same two teams doesn't work. The game uses only one
> backup direction per pair. So it's one-way: either we back you up or you
> back us up, and we'll do the other direction with your pass-mate.
>
> Terms either way, no standby fee:
> • Buyer pays per Mb of its own traffic carried that arrives on time: Web
>   $0.80, Video $0.80, Calls $20, Trading $5. Each is below what that Mb
>   earns the buyer, so it's worth sending everything.
> • For every Mb that arrives late, the seller pays the same price back.
> • Cap $200 a round, 3 rounds.
>
> Heads-up from our tests: a switch running the starter program sends
> backup traffic back to the town it came from, so almost none of it arrives
> on time. Under these terms, a seller in that state pays the refund. Check
> your exit choice before selling backup to anyone.
>
> Tell us which direction you'd like and we'll post the file for you to sign.

**W2, Burst Lanterns** (counter to #671):

> Thanks for the file. $1 plus $0.10/Mb doesn't work for us: carrying you
> through a 2.7 s pass hit costs us about $30 of our own Zoom and Jane Street
> share, because your q goes up and ours goes down. We'll sell you backup at
> no standby fee, paying only for Mb that arrive on time: Web $0.80, Video
> $0.80, Calls $20, Trading $5. And we pay the same price back for every Mb
> that arrives late. In our kit test, that's about $80 for a pass hit,
> against about $135 of value to you. Cap $200, 3 rounds. We'll post the file
> shortly. Please decline #671 once you've seen it.

**W2, bevo_baddies:**

> Update from JalebiStreet on backup: a mutual backup between the same two
> teams doesn't work (the game uses one backup direction per pair), and
> Burst Lanterns is buying from us. So we'd like to buy backup from you: no
> standby fee, we pay per Mb of our traffic you carry that arrives on time
> (Web $0.80, Video $0.80, Calls $20, Trading $5), and you pay the same back
> for any that arrive late. Cap $200, 3 rounds. One thing to check: the
> starter program sends backup traffic back to where it came from, so it
> arrives late. Under these terms you'd pay that back, so check your exit
> choice first. If you're in, we'll post the file for you to sign.

## 8. Open decisions

1. Apply the tie-break fix (with tests and practice runs), then upload.
2. Confirm the Round 3 cutoff time on the website.
3. Keep or drop the "starter sends backup traffic back" warning in the messages.
4. Optionally report the one-direction-per-pair behaviour on Ed.
