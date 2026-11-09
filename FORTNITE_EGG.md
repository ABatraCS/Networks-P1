Here's the full Fortnite cheater rule (Egg 13, won by claim 12 in bundle B), and how it handles second boundaries. It doesn't really handle them; it won because the cheater's pauses happened to line up with whole seconds.

## What the switch logs
Every switch counts each customer's packets in **1-second windows** and reports the totals. The detector takes, for each second, **the highest count any switch saw** for that customer. That's usually the customer's own switch, so a reroute somewhere else doesn't change the number.

## The rule, step by step
For every customer:
1. **Normal rate:** the median of its per-second counts from second 1 to 38, written *m* below. Seconds 0 and 39 are skipped because they're partial.
2. **Steady customers only:** *m* must be at least 20 packets/s. That skips quiet customers, plus on/off ones like Amazon or Sync, whose median is near 0.
3. **Look for a dip followed by a catch-up**, for each second *s* from 1 to 37:
   - **Dip:** second *s* has at most *m* ÷ 5 packets, so it's nearly silent.
   - **Catch-up:** second *s*+1 has at least 1.6 × *m* packets, well above normal.
4. **Count those dip → burst pairs.** If any customer has **4 or more**, the answer is true.

In the truth runs the player's median was about 57 pps, so the bars were a dip of at most 11, then a burst of at least 91. The real pattern was a clean 0 followed by about 115, every 5 seconds, giving about 7 pairs per run. That passes easily.

Bundle B also contained two other rules (12–13 capacity, Steam surge). They were true in all of the cheater's test runs, so the bundle's answer came down to this rule.

## Dips and bursts across second boundaries
**The rule does not handle a pause that straddles two windows.** It only sees whole-second totals. If the player went silent from 4.5 s to 5.5 s instead of exactly 5.0 to 6.0:
- Second 4 would hold about half a second of traffic (~28), which is above the 11 needed to count as a dip.
- Second 5 would hold the other half plus the burst, spread over two seconds.

So no clean "dip then burst" pair would appear, and that cycle wouldn't count. If enough cycles straddled boundaries, fewer than 4 would remain and the rule would say false.

**Why it still won:** in every truth run, the player's silences fell exactly on whole seconds (5, 10, 15, …). Each dip was a full 0 and each catch-up landed entirely in the next second. The claim runs evidently kept that timing, since all 10 test runs passed.

**If you wanted it robust to boundaries**, you'd compare two-second sums instead of single seconds: a dip over seconds *s* and *s*+1 together, then a surplus over *s*+1 and *s*+2. Or count in 100 ms windows, which is what your friend did. Egg 13 is already won, though, so there's no need to change it.