# Round 8: agreement state and open items, by severity

Read API `as_of` 2026-12-07T20:50:05Z (Mon 14:50 CT), saved as
`runs/state-2026-12-07T2050Z.json`. **Round 8 cutoff: tonight, 22:00 CT.** Round 9, the
last: Wed Dec 9, 22:00 CT. Check the website before clicking. Nothing here is
decided; decisions go in [round-decisions.md](round-decisions.md).

**Changed since this read:** jknetwork withdrew #1942 and signed #2008 at $0.70, so skip item 2.
Offers made later today are in [round-8-karmanyaah.md](round-8-karmanyaah.md).

Dollars are per round. "Sim" is a cfsim paired difference (sd in brackets) from
[round-7-findings.md](round-7-findings.md) or the `missing-agreements-*-r7.md`
notes. **[inf]** means inferred, not checked.

## State

| | |
|---|---|
| Changed since 2026-12-06T06:07Z | 123455 declined W1 #1459 (Dec 7, 01:31 CT). jknetwork proposed W1 #1942 (Dec 6, 09:22 CT) |
| Waiting on us | #1942 only |
| Our offers waiting on others | **None.** Every unsigned Round 7 offer lapsed or was declined |
| Renew tonight unless declined | 33 one-round files (34 less #1459). Either side can still decline until 22:00 |
| Run through R8, then renew | 36 files; only W1 #420 (123455 peering) is declined |
| Run through R9 | W1 #1139, W3 #1256 and #1257, W4 #1277 |
| No agreement in R8 | W1 Silent Falcons, Jumbo Comets, Packet Lanterns, jknetwork, dinnyrob19, Lucky Comets; W2 Silent Falcons |

Joint-bid files are left out of these counts.

## Critical: tonight, and doing nothing loses money or the offer

1. **W1 123455: #1459 ends, but our switch still treats them as a buyer.**
   - In R8 only peering #420 is left. The R7 build (`ca6342b0`) still has
     `transit w1 AS3 $0.50/Mb` and `w1 123455 allow`, so they would get our transit
     and the IXP 1 cache free. R7: 705 Mb crossed and they paid $100 (the cap).
   - If no new file is signed: remove the AS3 line from `signed.txt`, set
     `w1 123455 block`, rebuild, upload. This follows TODO.md ("Do not send transit from
     anyone that we don't have a transit agreement with").
   - **Trap:** `tools/sync_sales.py` flips the cache line but neither removes nor warns
     about the hand-written AS3 line.
   - **Round 9:** #420 ends too, so without a new file we have no link with 123455 in
     W1. Sim without both files: −$296 (30).
2. **W1 jknetwork #1942: sign or decline; it lapses at 22:00.**
   - jknetwork buys transit from us: $0.50 per on-time Mb either way, no free
     allowance, cap $200, 1 round, renews. Our lapsed #1820 asked $0.70, cap $250.
   - Sim at these terms: +$149 (16) over 6 seeds, against no file with jknetwork and #1459
     ended. They pay about $116 and the #1139 bill falls $62.
   - Before signing: a person downloads the wasm so we can check what it pays (API
     sha256 `2bb3ceb3…`).
   - If signed: add `transit w1 AS23 $0.50/Mb` to `signed.txt` (the commented line says
     $0.70). Without it, jknetwork gets Network Champions' routes, which cost us $0.80.

Both end in one new switch build, uploaded and dry-run before 22:00. Steps:
[round-8-karmanyaah.md](round-8-karmanyaah.md).

## High: $100 or more a round, the status quo holds if we do nothing

3. **W1 Network Champions #1139 costs more than it brings:** sim without it +$162 (9).
   Runs through R9 at $0.80; R7 bill $430. Ending it needs both signatures. **Switch fix
   on tonight's list:** stop telling them about network, whose $400 cap already binds. Sim
   +$151 (12), and our own traffic keeps the route.
4. **W1 sales not re-offered.** Sim against the pre-R7 setup: LAN Lords transit +$169
   (22); Silent Falcons transit +$157 (24) or peering +$111 (17), though they have never
   replied; one more IXP 6 buyer about +$197 (22), less with each extra buyer because the
   microwave fills up. The `.wasm` files are not on this machine: rebuild first.
5. **W1 network #1614: the $400 cap binds** (R7 uncapped: $603). A $0.70 tier without
   Network Champions' routes: sim +$321 (15), about +$190 at real R6 volume [inf].
   Decline #1614 only after they sign the new file.
6. **W2 bevo_baddies: cache still blocked, no file signed.** Cache access: sim +$136
   (17). Full transit: +$149 (3). Offer both, sign one. Earlier offers lapsed.

## Medium: smaller, or a switch fix rather than a deal

7. **W1 LAN Lords gets our sector 0 routes free** (`PEER_SWAP_EXPORTS`, W1-EXPORT-001/002).
   The R7 note said to delete the swap for R8 unless they signed #1828, which lapsed.
   If agreed, it goes in tonight's build.
8. **W1 microwave inbound loss:** 16–35% of Web and Video from Network Champions, GPT 1
   and bevo_baddies. PR #55 (queueing) is unmerged and has had no website dry run.
   Signing #1942 adds load.
9. **W2 GPT 1 #1273 loses 46% of what we hand it.** Keep the file (sim −$267 (75) without
   it, overstated because the sim's GPT 1 loses nothing); consider ranking it lower.
10. **W3 Network Champions #629 drops 49% of our Video,** two rounds running. Route
    around it; the peering renews after R8.
11. **W3 jknetwork cache access:** blocked since they declined #1522. Re-offer at about
    $50, perhaps alongside #1942. Their peering #841 renews tonight and is worth $289.
12. **W2 123455 #434:** declining is +$33 (13) in our least accurate world (+11%).
    Suggest keeping it: Burst Lanterns' #1616 resells those routes.
13. **W2 Silent Falcons peering:** +$60 (5). They have not answered any of our offers.
14. **W1 smaller price gaps:** #1815 (bevo_baddies) at $0.70 instead of $0.20 was +$57
    (5); #1848 (GPT 1) hit its $100 cap at $113.

## After tonight's results, before Wed Dec 9, 22:00 CT

15. W1 123455: a new file for R9, or no link (item 1).
16. W2 RedBull #498 comes up for renewal: sim −$84 (6) without it, so keep.
17. Check the 35 files renewing into R9 for new declines.
18. Last-round routing for customers without an on-time clause: [tips.md](tips.md).

## Low

19. Private interconnects are uninstalled in all four worlds (low value: R3 peak port load
    was under 60 of 200 Mb/s).
20. Other teams' deals since R7 are unknown until a person saves the Ledger page.
21. The repo's `rules.json` has an old schedule (10:00 cutoffs); the API's says 22:00.
