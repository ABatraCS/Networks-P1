# World 4 notes

## Rapid Otters (AS18): what transit is worth (2026-11-17)

Sources: API state as of 2026-11-17T21:42Z, the W4 R1/R2 replays
(`runs/replay-w4-r*.simlog`) and `api-snapshot/readings-w4-r2.csv`.
Per-round estimates on R2 traffic, holding the other sector-3 teams'
Trading q fixed. Calculation: `w4_ro_value` (below).

**Status at 21:42Z:** our peer file #636 is signed by us, **unsigned by
Rapid Otters**. They have made no other offer. Our $0.70 transit offer #1136
lapsed. The old-form peering (#14) ends at the Round 3 cutoff (22:00 CT).

**Summary (per round, over free peering unless stated):**

| Deal | Value | Notes |
|---|---|---|
| Peer, #636 (vs nothing) | ≈$140–180 | Sign first. |
| Sell them transit | ≈+$100–160 at $0.50–0.80 | Cap above $160. |
| Buy transit from them | +$72 at $0.50, +$36 at $0.70, $0 at $0.90 | Only if Toyotathon and networkarena are *not* their customers (§3a). |
| Both buy and sell | — | Don't: one label routes, both bill (§4). |

**Their offer (chat, Mon Nov 16 21:57):** they buy transit from us at
$0.50/Mb, cap $300, or "swap transit" on the same terms.

- **Selling at $0.50: take it.** It is worth ≈+$90–100 a round over peering.
  As their provider we also get their customers' routes. If Toyotathon and
  networkarena are their customers, that gives us sector 5 too, and they pay
  for that traffic.
- **Sign the transit file instead of #636, not as well.** If the peer link
  is read first, routing stays peering while the file still bills. Withdraw
  #636 once the transit file is up.
- **Swap as two $0.50 files: no.** The payments cancel to $0, only one label
  routes (§4), and R33 flags offsetting payments.
  - If Toyotathon and networkarena are their peers (not customers), a swap
    is worth ≈$160 to us vs ≈$100 for selling alone.
  - Do it as #636 plus export exceptions in both routing policies (like
    W1-EXPORT-001), not as two transit files.

**Ask Rapid Otters:** sign #636, and say whether Toyotathon (#383) and
networkarena (#706) buy from them or not.

**Also expiring at tonight's cutoff:** #509 (123455 buys from us) and #555
(dinnyrob19 sells to us at $1.20) are both unsigned by us (§3a).

### Where Rapid Otters sits

- Sector 4, slot 1. Its west hub meets our east hub at IXP 4.
- Its east hub is at IXP 5, where RedBull's microwave (IXP 1→5) and
  Toyotathon's ordinary link (IXP 5→1) land.
- In R2, Rapid Otters carried RedBull (AS6) both ways (31 Mb), plus inbound
  traffic from AS1 and AS3. Our outbound to AS1 and AS3 had no route.

### Why our Tier-1 traffic matters

Our switch (`tier1.rs`) drops Web, Video and Trading whose route is the
Tier-1. In R2 that was ≈294 Mb of our own outbound to sectors 0, 1, 5, 6
and 7, all dropped at our access switches. Inbound from those sectors still
arrives on the Tier-1 at $1.50/Mb. So a route through a neighbour turns
dropped traffic into paid traffic: $1/Mb home price.

### 1. Peering (#636) vs nothing: ≈$140–180 a round

| What peering keeps | $/round |
|---|---|
| Direct traffic with Rapid Otters (≈75 Mb) | +$94 |
| Rapid Otters' Trading on time (Jane Street q 7/28 → 8/28) | +$51 |
| RedBull, if Rapid Otters still passes it to us | +$37 |

### 2. Selling transit to Rapid Otters: ≈+$100–160 a round over peering

Our sale to 123455 (Rapid Otters' sector-mate) is a measured comparison. In
R2 it carried 124 Mb to sector 2 (AS9–12) plus 75 Mb direct: $98.84 at
$0.50/Mb. Rapid Otters would get the same sector-2 reach, so expect
200–245 billable Mb.

| Price | Value |
|---|---|
| $0.50 | ≈$100 |
| $0.70 | ≈$140 |
| $0.80 | ≈$160 |

- **Cost to us is low.** Tier-1 routes are never passed on, R2 had no
  transit drops, and our crossing (second cable, 200 Mb/s) ran ≈57 Mb/s.
- **Expect ≈10% less** in Round 3: a pass outage stops transit for 2.7 s.
- **Cap above $160**, or it binds at $0.80.
- **Their likely ceiling ≈$0.90/Mb**: $1.50 × the 124/199 share of their
  traffic that goes beyond us.
- **Trading through us is on time.** 123455's sector-2 Trading takes the
  same path and was almost all on time, which supports a separate, higher
  Trading price.

### 3. Buying transit from Rapid Otters: general model

Before we knew their partners, the estimate was ≈−$40 to $0. They do reach
sector 5, so see §3a for the current number.

- **Every Mb on the border is billed**, including the ≈121 Mb that is free
  under peering: ≈$85 a round at $0.70 before any gain.
- **Each far AS Rapid Otters adds** is worth ≈$16 a round at $0.70. Our
  dropped outbound starts earning and inbound leaves the Tier-1. If only
  outbound moves (as in R2), it is ≈$4.50.
- **Evidence supports only RedBull and the ASes behind it** (1–3 ASes):
  ≈−$37 at $0.70.

| ASes added | Break-even price |
|---|---|
| 3 | $0.53 |
| 4 | $0.61 |
| 8 | $0.82 |

- **The only big upside is sector 5 (AS21–24).** Trading to them through
  Rapid Otters takes ≈22 ms, under the 30 ms target. Each on-time AS adds
  ≈$47 (all four: +$159), so the deal would be worth ≈+$140 at $0.70.
- **Trading through RedBull's microwave is late** (≈34 ms; R2 readings
  agree).
- **To check on the ledger:** Rapid Otters' Round 3 files with AS21–24 and
  with RedBull. The read API does not show them.

### 3a. Rapid Otters' Round 3 partners (ledger screenshot, 2026-11-17)

Signed in W4, kinds not shown on the ledger:

| No. | Partner | AS, sector | Rounds |
|---|---|---|---|
| 383 | Toyotathon | AS21, sector 5 | 3–5 |
| 706 | networkarena | AS24, sector 5 | 3–4 |
| 512 | 123455 | AS19, sector 4 | 3–5 |
| 560 | dinnyrob19 | AS20, sector 4 | 3–3 |
| 88 | GPT 1 | AS17, sector 4 | 3–3 |

RedBull did not appear in the part of the ledger we saw.

**So Rapid Otters does reach sector 5: two ASes, AS21 and AS24.** Both west
hubs sit at IXP 5, so Trading takes ≈22 ms and arrives on time. Buy value
over peering, with n = 2 and k = 2:

| Price | Full case | Outbound only | No Trading gain |
|---|---|---|---|
| $0.50 | +$72 | +$43 | −$17 |
| $0.60 | +$54 | +$28 | −$35 |
| $0.70 | +$36 | +$13 | −$53 |
| $0.80 | +$18 | −$2 | −$71 |
| $0.90 | $0 | −$17 | −$89 |

Almost all of this is Jane Street Trading (+$89). Bulk alone does not pay
for the border billing.

**The kind of deal decides the answer.**

- If Toyotathon and networkarena *buy* from Rapid Otters, they are its
  customers. Under the usual rule, Rapid Otters then announces them to its
  peers, so peering (#636) already gives us sector 5 for free and transit
  adds nothing.
- If Rapid Otters peers with them or buys from them, only transit gives us
  sector 5.
- If Rapid Otters buys from Toyotathon, transit could also reach sectors 0
  and 1 over Toyotathon's IXP 5→1 link. That is more reach, but the
  Trading there is late.

Ask Rapid Otters, or check the payments on the ledger after Round 3.

**Our W4 Round 3 gaps (API, 21:42Z):**

- #509, 123455 buying from us: we have not signed it.
- dinnyrob19: only #555 (we buy at $1.20) exists, unsigned by us.
- The old peerings end at the cutoff.

Without these, AS19 and AS20 traffic is reachable only through Rapid Otters
if we buy transit, or not at all.

### 4. Do not sign both, and watch peering plus transit

In the kit, `rel()` in `src/a4/mod.rs:333` uses the **first** peer or
transit link for a pair, while every signed file bills. So:

- **Buy and sell together** would net to (sell − buy) per Mb with only one
  label deciding routing. Offsetting payments are also what R33 flags.
- **Peering plus a transit file** may route as plain peering while billing
  transit.

Untested in the kit. Pick one file per pair.

### Calculation

Inputs, all measured in W4 R2:

- Far AS: 14.9 Mb out, 14.5 Mb in (Web and Video).
- Border under peering: 121 Mb.
- Direct traffic: 37.2 Mb out, 37.8 Mb in.
- Jane Street: $800 contract, our q 0.281, income $339. That puts the other
  sector-3 teams' sum of q² at 0.1073.

Formulas:

- Buy, vs peering:
  `n·(14.9·(1−p) + 14.5·(1.5−p)) + ΔJaneStreet(k) − 121·p`,
  where n is the far ASes added and k of them have Trading on time.
- Jane Street income: `800·q²/(q² + 0.1073)`, with q = (on-time
  destinations)/28.
- Sell: `s × 199`.

## Rapid Otters transit: how the deal went (2026-11-16 to 2026-11-17)

Times are Central unless marked Z (UTC). API reads by `na4.py`, key loaded
from `.env`.

### Timeline

| When | Who | What |
|---|---|---|
| R1–R2 | both | Old-form peering #14; it ends at the Round 3 cutoff. Our offer #1136 (we buy at $0.70) lapsed. |
| Mon Nov 16 21:57 | Rapid Otters (chat) | "Will you be willing to take a transit agreement in world 4, with us buying 0.5 per mb, cap 300 from you? … We will also be willing to do a swap transit with the same terms." We missed this message. |
| Tue Nov 17 day | us | Valued the options (sections above). |
| Tue Nov 17 18:26 (00:26Z) | Rapid Otters | Signed our peer file #636 (Rounds 3–5). |
| Tue Nov 17 18:38 | Rapid Otters (chat) | "nvm, we'll sign a free peering for this round, but let us know if you'd accept that for r4!" |
| Tue Nov 17 19:43 (01:43Z) | us | Uploaded #873, `w4_rapid_otters_buys_from_jal.wasm`. |
| Tue Nov 17 19:46 | us (chat) | Offered to export routes both ways if they sign before 21:30 (text in PR #50). |
| Tue Nov 17 ~19:50 | us | Opened PR #50, `w4-rapid-otters-export`: W4-EXPORT-001/002. |
| Tue Nov 17 20:22 (02:22Z) | Rapid Otters | Proposed their own file #876, `world-4-rapid-otters-buys-jalebistreet-t`, signed by them. |
| Tue Nov 17 20:26 | us | Validated #876 (below). |

#873 terms: $0.50/Mb on all traffic either way, cap $300, 3 rounds,
renewing. Its `would_have_paid` is R1 $37.92 and R2 $60.36. The source is in
`submission/transit_sell/`, gitignored, and the crate in
`examples/agreements/transit_sell/`.

### Decisions and why

- **Peering first.** It is worth ≈$140–180 a round vs nothing. Done (#636).
- **Sell transit at $0.50, yes.** It is worth ≈+$90–100 a round over
  peering. Their probable ceiling is ≈$0.90, but there was no time to
  counter before the cutoff.
- **Two transit files at the same price ("swap"), no.** Payments cancel,
  only one relationship routes, and R33 flags offsetting payments.
- **Peer and transit together: allowed, but routing may follow the peer
  file.** The kit's `rel()` (`src/a4/mod.rs:333`) uses the first peer or
  transit link for a pair. If #636 wins, the usual rule would not give
  Rapid Otters the routes they pay for. Fix: PR #50 exports them explicitly
  in our policy, whichever label wins.
- **Known side effect of PR #50.** Our seat is AS13 in W3 too, where AS18 is
  Lucky Comets. If W3 peering #809 is signed, they get the same exports
  there, unpaid.

### Validation of #876

Local copy: `runs/0a7954ebd0d7.wasm`.

- **Integrity.** The sha256 `0a7954eb…72b36` matches the API. No imports;
  exports `memory`, `settle2`, `settle_buffer`; ABI 2.
- **Deal.** The embedded deal matches the website: W4, Rapid Otters buys
  transit from JalebiStreet, $0.50 per Mb on time, either way, every class,
  cap $300, 1 round.
- **Real readings (kit).** Run on our W4 readings, it pays R1 $37.92 and R2
  $59.36, Rapid Otters to us. That equals our own on-time calculation; the
  $1 below #873 in R2 is the 2 Mb late or lost.
- **Edge cases.** All $0 or clamped as they should be:
  - Late or lost traffic: $0.
  - Trading and Calls: $0.50/Mb.
  - Rows involving other teams: ignored.
  - u64-size readings: clamped to $300, no trap.
  - No rows: $0.
- **Differences from #873.**
  - On-time billing: we earn nothing for late traffic; fair.
  - 1 round, then it must be renewed.
  - The attached source name is truncated, so the wasm itself was tested.
- The temporary test file was deleted after the run.

### To-click list before the 22:00 cutoff (a person does each)

1. Sign #876.
2. Withdraw #873, or two paid files would both bill.
3. `git switch w4-rapid-otters-export && make program`. Upload
   `submission/switch.wasm` and wait for its dry run. If it misses the
   cutoff, tell Rapid Otters at once.
4. Decide on W3 #809 (Lucky Comets peering) given PR #50's side effect.
5. Before Round 4 (1-round file): decide whether to renew #876 and at what
   price.
