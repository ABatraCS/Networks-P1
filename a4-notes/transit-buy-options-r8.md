# Transit we could buy in Round 8 / Round 9

Options only; the team decides. Source: saved read API state `runs/state-2026-12-08T0255Z.json`
(`as_of` 2026-12-08T02:54:57Z = 20:55 CT). A person checks the website before clicking.

## Quick pass (before the R8 cutoff)

Written ~21:45 CT Mon Dec 7. No sim: this pass uses the neighbour lists and our agreement files only.

**Bottom line: we found no transit purchase that is quick and clearly worth offering before 22:00 CT.**
Reasons:

1. **We already reach neighbouring sectors directly.** At our two IXPs, every AS in our own sector and in both
   neighbouring sectors already has a direct file with us that runs in R8. Most are free peering. The 1-round
   peering files (W1 LAN Lords #1428, W1 Bmobile #571, W3 jknetwork #841) renew because no one has declined
   them. The gaps are below.
   - **Silent Falcons**: W1 AS11 (sector 2) and W2 AS27 (sector 6). The free peering offered at 21:36 CT is
     the right file. They let all 15 of our earlier W1/W2 offers lapse without signing, so there is nothing to add.
   - **W1 123455** (AS3, sector 0): peering #420 runs through R8. They declined its renewal, so it ends after
     R8. That is an R9 question.
   - **W4 GPT 1** (AS17, sector 4): we buy transit from them under #1573, and we declined its renewal tonight.
     If the $0.50 / cap $150 replacement is not signed by both by ~21:55, **undo the #1573 decline** (see
     round-decisions.md). The sim says we lose $368 without it. This is the only W4 item tonight.
   A seller in a neighbouring sector would mostly re-carry traffic we already deliver to its peers for free.
   The only thing it adds is reach two sectors away, which our current providers already cover.
2. **Adding a transit file next to an existing peering file does nothing.** The platform labels a pair by its
   lowest-id file, so the pair stays "peer" (the R7 label trap). The peering file would have to end first, and
   every one we have runs into R8. A transit file from a team we peer with is therefore not a fix for tonight.
3. **W1 microwave (IXP 2 to IXP 6): don't buy across it.** Its inbound queue at switch 55 already drops about
   28% of the traffic it carries (R7, round-8-karmanyaah.md section 3). Four far-side buyers now share it too
   (#2008, #2047, #2048; #2045 and #2046 are open). Buying more inbound transit over it would compete with
   paying buyers.
4. **No time is lost by waiting.** A file signed after 22:00 starts in R9 anyway. The full R9 analysis follows
   below.

## Full analysis for Round 9

To follow.
