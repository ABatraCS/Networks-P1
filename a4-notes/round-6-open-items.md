# Round 6: done, left, and not yet investigated

Written 2026-12-02 evening, before the Round 6 cutoff (22:00 CT, 2026-12-03T04:00Z).
Agreement state from the read API `as_of` 2026-12-02T23:31:42Z. Dollar figures
are Round 5 estimates; **[inf]** means inferred, not checked. Decisions and
reasons are in [round-decisions.md](round-decisions.md); options with numbers
in [round-6-decision-sheet.md](round-6-decision-sheet.md); per-world losses in
[lost-utility-r5.md](lost-utility-r5.md).

## Done tonight

| World | What |
|---|---|
| W4 | Declined #1101 (LAN Lords peering): #1438 transit makes them our provider from Round 6 |
| W4 | Declined #82 (GPT 1 peering) and signed #1573 (GPT 1 transit, $0.50 per on-time Mb, cap $250); both confirmed in the API |
| W4 | #1278 (Rapid Otters transit) declined earlier (Arnav): peering only from Round 6 |
| W1 | network signed peering #1602 (from Round 6) |
| W1 | Offered network full transit (#1614, open) and sent the message |
| W1 | Offered backup buys to network and Stray Lanterns (the same files lapsed in Round 5 as #1444, #1445) |
| W2 | Offered Burst Lanterns cache access and full transit |
| W2 | Offered bevo_baddies two files (assumed cache access and full transit) |
| W2 | Asked network to sign peering #1604 |
| W2 | Re-offered Packet Lanterns near transit (on-time billing) |
| W3 | Confirmed #1060 can't be ended early (the page has no cancel action): it runs through Round 6, and 123455's routes via #1544 arrive from Round 7 |
| — | Dashboards: "Unpaid transit" flag on the Agreement traffic tab; peer+transit flag only where we buy; replay decoder rebuilt; `make site` running |

## Left before 22:00 CT

1. **About 21:45–21:50: check signatures (read API), then rebuild the switch if needed.**
   - Burst Lanterns or bevo_baddies signs cache access or transit → `allow` in `examples/a4_switch/cache_access.txt`.
   - network (#1614), Packet Lanterns, Burst Lanterns or bevo_baddies signs transit → a line in `examples/a4_switch/signed.txt` (each has peering beside it, so without the line they pay but get no customer routes).
   - `make test && make program`, then a person uploads `submission/switch.wasm` and checks the dry run.
   - Backup signatures need no switch change.
   - `examples/a4_switch/` has uncommitted edits from someone else (`cache_access.rs`, gate tests): check them before building.
2. If Burst Lanterns or bevo_baddies signs **both** its files, it pays twice for the cache: cancel one.

## Open decisions (doing nothing keeps today's setup)

| World | Decision | Numbers |
|---|---|---|
| W3 | Free transit from the shared AS13 seat | ~424–506 Mb a round carried unpaid, against $543 a round paid by W4's three buyers whose lines cause it |
| W1 | LAN Lords route swap (W1-EXPORT-001/002) | ~29 Mb a round free; keeping it is goodwill while #1422 needs their signature |
| W2 | Cache gate for Burst Lanterns and bevo_baddies if they don't sign | Blocks ~389 Mb a round of cache traffic to two sector-mates whose peerings carry ~390 Mb on time for us |

## After the Round 6 results

- W4: check reach through LAN Lords (AS30) and GPT 1 (AS17) on the Agreement traffic tab. Decline #1438 or #1573 before the Round 7 cutoff if either brought nothing beyond itself.
- W1 Network Champions #1139 and W2 RedBull #498: terms end after Round 6, so renewal decisions (and price asks, below).
- W3: check reach through 123455 (AS3) once #1060 ends (Round 7).
- Auction 3 closes Thu Dec 3, 20:00 CT: #1422 (network has asked to withdraw from it) and a possible second shared cache.

## Not yet investigated or optimised

### Prices on what we buy

| World | File | Today | Not yet tried |
|---|---|---|---|
| W1 | #1139 Network Champions | $0.80 per on-time Mb, $234 a round; term ends after Round 6 | Renegotiate at renewal: GPT 1 sells at $0.65 elsewhere; our $0.70 counter (#1233) was never resolved. Each $0.10 off saves ~$29 a round. #1422 is the alternative |
| W2 | #434 123455 | $0.85 on every Mb (late included), $124 | Ask for on-time billing or $0.65: ~$50 a round. 1 round, renews |
| W2 | #498 RedBull | $0.85 on every Mb, $81, inbound only; term ends after Round 6 | Lower price or on-time billing at renewal; never discussed |
| W2 | #1273 GPT 1 | $0.65 on-time, $136; 41% of what we send is lost | Cause never checked (their capacity, our queues, the path). The loss costs home pay, not fees |
| W4 | #1438 LAN Lords | $0.80 on-time, cap $800 | A free allowance (~$24 a round) or a lower price, once Round 6 shows their reach |
| W2, W4 | Backups #1270 (bevo_baddies), #1449 (Anycast Owls) | Paid $45.60, $43.92 | Prices never compared with what the backup carried; the subagent says each saved more than it cost [inf] |

### Prices on what we sell

- Free allowances (80 / 160 Mb) were set from Round 3–4 peering volumes and never checked against Round 5 (e.g. W1 Bmobile paid $47.90 on 256 Mb).
- W1 123455 #1459: the $100 cap binds (uncapped $223). Left alone because most of those Mb are our traffic: a judgment, not data.
- W4 full-transit tier (resell LAN Lords and GPT 1 routes at ~$0.90): not built; waits on Round 6 showing the routes.
- $0.50 near transit never tested at a higher price with buyers who renew every round (GPT 2, Bmobile).

### Network and switch

- W3 Network Champions path delivers 46%, ~$93 a round lost; alternatives never checked.
- W1: ~$223 of home loss the subagent couldn't explain [inf].
- Jane Street q is 0.23–0.46 in every world ($25–291 a round per world). Ranking low-latency routes for Trading destinations never tried. The policy picks one neighbour per destination AS, but every address block is one class (`.32` is Jane Street Trading), so the switch can already choose the link per class among the links to that neighbour and the Tier-1.
- W3 shared-seat leak: inferring the world from AS paths (AS3 only in W3, AS30 only in W4) works only on some calls; its coverage was never measured.
- Switch backup preference, per-prefix split across backup sellers, and loop guard: not built (the lower port wins). The platform allows one backup per pair, any number of sellers, and offers each seller's route for each of our blocks.
- W1 Calls over the Tier-1 are always late: a switch change saves ~$11 a round.
- Round 5 statements: payments never checked against each file's terms.

### Partners and reach

- W4 sector 1 (AS5–8): no lever found.
- 123455's W4 link across the ring: buying over it deferred (label risk to #509's income).
- Silent Falcons: 10 files lapsed, no reply ever.
- Selling transit to W3 neighbours: undercut by the shared-seat leak (they already get our routes free).

### Route choice, backups and agreement levers

Per-class link choice, splitting across backup sellers, and ways to cut
signing clicks (after the professor's reply to our Ed draft):
[routing-and-backup-options.md](routing-and-backup-options.md).

### Cheapest next

- Price asks on #434 and the #1139 / #498 renewals: one message each.
- GPT 1 W2 loss cause: offline, from the replay.
- Free allowances against Round 5 volumes: offline.
