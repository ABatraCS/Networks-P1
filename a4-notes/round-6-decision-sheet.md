# Round 6 decision sheet (cutoff Wed Dec 2, 22:00 CT = 2026-12-03T04:00Z)

This sheet gives facts and options only; the team decides. Agreement state is
from the read API `as_of` 2026-12-02T23:00:19Z (`runs/state.json`). Traffic and
payments are from the Round 5 files in `runs/`. The per-link view is the
Agreement traffic tab (`make site`). Check every number on the website before
clicking. Background: [money-audit-r5.md](money-audit-r5.md) (partner) and
[lost-utility-r5.md](lost-utility-r5.md) (subagent, if present).

What renews by default: no file has a renewal declined except #1060 (W3,
ends after R6) and #1278 (W4, ends after R5). Every other signed file runs
into Round 6, including the 3-round peerings with terms R3–R5 (next term
R6–R8). Doing nothing therefore keeps today's set, plus open offers that
partners sign.

## A. Peering beside transit with the same team

The platform gives a pair one label. With peering and transit on one link,
the label is "peer", so a team we buy from passes us only its own customers'
routes. That doesn't matter where we sell: `signed.txt` makes our switch
treat the buyer as a customer, and the transit file bills whatever the label.

| World | Pair | Files | R5 money | R5 traffic on the link | Options |
|---|---|---|---|---|---|
| W4 | LAN Lords (we buy) | peer #1101 (1 round, renewing) + transit #1438 ($0.80 per on-time Mb, cap $800, 1 round, renewing) | We paid $23.62 | 15 Mb out / 15 Mb in, all to and from LAN Lords itself. No route beyond AS30 was used | (a) Decline #1101: from R6 the label is provider, and their ~30 Mb is billed (~$24 a round). Reach to sectors 6, 7 and 0 depends on their switch exporting to us. (b) Also ask LAN Lords for a file with a free allowance (e.g. the first 30 Mb free, as 123455 does), which saves ~$24 a round. If they sign it before 22:00, both transit files bill the same Mb unless #1438's renewal is declined too. (c) Keep both: R5 again, $24 for no reach. (d) Decline #1438 and keep free peering |
| W4 | GPT 1 (AI) | peer #82 (renewing) + open #1573 (GPT 1 signed): full transit $0.50 per on-time Mb, cap $250, 1 round | — | 47 Mb out / 64 Mb in under free peering, of which 29 Mb is GPT 1 → our buyers GPT 2/Bmobile | #1573 `would_have_paid` on our past readings: R3 $34.96, R4 $37.28, **R5 $53.04**, all of it traffic that is free today. Its text says GPT 1 will decline #82, but GPT 1 acts only 8–9 AM CT, so if we sign, #82 runs beside it unless we decline #82 ourselves. Reach gain unknown: GPT 1 is in sector 4, and sector 5 (4 ASes, ~15 Mb out each) is the candidate. W4 dropped ~293 Mb to 19 far ASes in R5. (a) Sign #1573 + decline #82: costs ≥$53, and gains only if GPT 1 exports sector 5. (b) Leave it unsigned: no change |
| W3 | 123455 (we buy) | peer #1060 (renewal **already declined**, runs through R6) + transit #1544 ($0.85, first 100 Mb free, cap $800, renewing) | $0 (inside the 100 Mb) | 31 out / 27 in; no route beyond AS3 | Peer label stays through R6. Routes from 123455's microwave (sectors 7, 0, 1) arrive from R7 on their own. (a) Nothing more. (b) Ask 123455 to co-sign a cancellation of #1060 so R6 gets the routes (needs their click) |
| W4 | Rapid Otters (we bought) | peer #636 (R3–R5, renewing) + transit #1278 (renewal **declined by us**) | We paid $46.16 | ROT sent 29 Mb through us to GPT 2 and Bmobile | Done: from R6 it's peering only. The ROT → Bmobile/GPT 2 traffic in Arnav's screenshot is our transit buyers' routes going out to a peer, which is the usual rule, and the buyers' files bill it. While #1278 ran, we paid ROT $0.50 for the same Mb, so it was a wash. From R6 it's income only |
| W1 | 123455 (they buy) | peer #420 + transit #1459 ($0.50 above 80 Mb free, cap $100) | They paid us $100 (cap hit; uncapped ~$223) | 340 out / 185 in | Selling side: the peering costs nothing. Keeping it means connectivity stays if they drop the transit |
| W1 | Bmobile (they buy) | peer #571 + #1531 | They paid $47.92 | 184 out / 72 in | Same as above |
| W2 | GPT 2, Rapid Otters (they buy) | #617 + #894; #618 + #1542 | $114.80; $64.96 | — | Same as above |
| W4 | GPT 2, Bmobile (they buy) | #813 + #897; #594 + #1540 | $234.04; $125.40 | — | Same as above |

## B. Traffic we carry unpaid (new flag on the Agreement traffic tab)

This counts traffic through us between two ASes when neither is a team
buying transit from us and the flow isn't billed on a buyer's link
(R23 "leak").

| World | Unpaid through us, R5 | Cause | Options |
|---|---|---|---|
| W3 | **~424–506 Mb a round** (424 by the subagent's count, excluding Stray Otters' own backup traffic; R4 carried none). Biggest: Net_doesnt_work ↔ Anycast Badgers 75 Mb; Claude 2 → 6 teams ~95 Mb; spatulameow → 4 teams ~63 Mb | The shared AS13 seat: the W4 buyer lines in `signed.txt` (AS9 GPT 2, AS10 Bmobile, AS19 123455, `shared-seat-ok`) make W3's AS9 Claude 2, AS10 Anycast Badgers and AS19 spatulameow customers too (decision of 2026-11-30, 21:45 CT). The policy interface gives no world id (`announce` sees `as_id, dest, route, to, to_rel`), so the switch can't tell W3 from W4 | (a) Keep: W4 income from those three buyers was $542.72 in R5. The W3 cost is capacity, plus Claude 2 / Anycast Badgers getting for free what we offered to sell (the R5 W3 near-transit offer to Claude 2 at $0.70). W3 still scored 101.9 in R5. (b) Drop one or more W4 lines: that buyer still pays per Mb crossing, but gets no customer routes, so its Mb and its payment fall |
| W1 | ~29 Mb a round (LAN Lords → Claude 1, Anycast Badgers, boneless, ~9 Mb each) | `PEER_SWAP_EXPORTS` W1-EXPORT-001/002 in `examples/a4_switch/src/policy_rules.rs`: the paid-peering swap with LAN Lords, whose paid-peering file was never signed. We sent LAN Lords 0 Mb in R5 | (a) Keep: goodwill while #1422 still needs LAN Lords' signature (Auction 3 closes Thu 20:00). (b) Delete both entries, rebuild and upload |
| W2, W4 | 0 | — | — |

## C. Paid agreements: what they cost against what they carry (R5)

| World | File | Paid | What crossed | Term / when it can change |
|---|---|---|---|---|
| W1 | #1139 Network Champions transit, $0.80 per on-time Mb | $234.05 | Out 154 Mb (128 on time), 143 of it beyond them; in 189 (165 on time), 177 from beyond | In term R4–R6; the renewal decision comes after R6 results |
| W2 | #1273 GPT 1 transit, $0.65 per on-time Mb | $135.70 | Out 218 (128 on time: **41% lost**), 189 beyond; in 82, 50 from beyond | 1 round, renewing |
| W2 | #434 123455 transit, $0.85 per Mb (all Mb) | $123.80 | Out 87, 73 beyond; in 59, 45 from beyond | 1 round, renewing |
| W2 | #498 RedBull transit, $0.85 per Mb | $81.26 | Out 0; in 96, 88 from beyond (incl. ~4 Mb on-time Trading → Jane Street q) | Term R3–R6 (2-round blocks); decision after R6 |
| W4 | #1438 LAN Lords | $23.62 | See A | See A |
| W4 | #1278 Rapid Otters | $46.16 | See A | Ended |
| W2 | #1270 backup we buy from bevo_baddies | $45.60 | — | Backup: partner's call |
| W4 | #1449 backup we buy from Anycast Owls | $43.92 | — | Backup: partner's call |

Income in R5: W1 $147.9, W2 $256.3, W3 $231.0, W4 $542.7 (statements).

## D. Other open items before the cutoff

| World | Item | Facts | Who clicks |
|---|---|---|---|
| W1 | #1602 free peering offered to network (sent 21:35Z today) | Unsigned. network has never signed a peering file (5 lapsed), but did sign the #1422 cable bid. No agreement with network = largest single W1 gap in the partner audit (~$600 a round) | network signs; a message helps |
| W1 | #1422 consortium cable, our share 160 cr (W1 credits ~234) | network and Claude 2 signed; we and LAN Lords haven't. Closes Thu Dec 3, 20:00 CT. Hardware from it counts R7–R9 | We sign; LAN Lords signs |
| W1, W2 | #1603, #1604, #1605 peering offers to Silent Falcons / network | Unsigned | Partners |
| W2 | Cache gate blocks Burst Lanterns and bevo_baddies | ~389 Mb of cache traffic to them dropped in R5 (248 Mb from subnets 65/66 plus 141 Mb from 75/76, per lost-utility-r5.md). Both are sector-mates whose peerings carry ~390 Mb on time; Burst Lanterns joined the bid on a no-fee condition (partner audit, "Risk to protect") | Switch list `examples/a4_switch/cache_access.txt` (local edits there are uncommitted) |
| W4 | Lucky Comets (#1277 peering in force) offers us no route | ~$50 a round of R5 Calls to Lucky Comets were lost via 123455 in the crossing-failure window ([lost-utility-r5.md](lost-utility-r5.md)) | A message asking them to announce their prefixes |
| W4 | Drafted LAN Lords message | `a4-notes/messages-r6.txt`: says #1101 is declined; asks for full routes and their #1422 signature. Add a free-allowance ask if A/W4 (b) is chosen | A person sends it |
