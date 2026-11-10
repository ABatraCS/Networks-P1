# Truth run 2: Customer, Traffic and Link odds

Historical rankings from around claims 9–11; the percentages below have not
been recalibrated. The remaining-egg snapshot in "What this means for run 3"
was refreshed on Nov 6 after claim 16. For newer evidence and corrections to
the sequence-number assumptions, see [the next-candidates audit](next-candidates/FINDINGS.md).

Candidates for the three non-Failure categories, read from run 2's
`team.log` and checked against run 1. Failure candidates are in
`FINDINGS.md`. Each percentage is the chance that a well-aimed claim
wins an egg we haven't already won.

**How the odds are set:**
- **Start from the kind of evidence** (see Calibration):
  - A physical anomaly with no normal cause, at the same place in both
    runs: about 90%.
  - A customer doing what customers of its kind do (its job, its preset,
    on/off sending): 10-15%.
  - Odd traffic in numbered packets: 10-15%. Our logger's notes say
    planted traffic is never numbered (`UNNUMBERED_BIT` in
    `examples/our_logger/src/lib.rs`). Numbered packets therefore come
    from a configured customer app.
- **Then subtract detector risk:** the chance that our detector can't tell
  a near miss from the egg.

**What the handout says a Customer egg is:**
- A named customer does something (practice: "Spotify pauses ≥10 s").
- Near misses: another customer does it, or it doesn't last long enough
  (a 2 s pause).
- Claim runs reshuffle the address ranges, so the detector has to
  recognise the customer by its traffic, not its prefix.
- So a Customer candidate has to be one customer, the same one in both
  runs, doing something its kind doesn't normally do.

## Ranked

| # | Candidate | Category | Odds |
|---|---|---|---|
| 1 | S6 to S7 has a shallow buffer | Link | **80%**; claimed as C11, lost |
| 2 | Both Syncs start at 19 s | Customer | 15% |
| 3 | Home users' UDP, 15 to 29 s | Traffic | 10% |
| 4 | The 13-14 delay as a Link egg of its own | Link | 5% |
| 5 | Akamai users' connection churn | Traffic | 5% |
| 6 | Fastly to 120 Home users in 0 to 3 s | Traffic | 3% |
| 7 | One camera losing 2/3, read as a Customer egg | Customer | 3% |

Expected wins from all seven, before C11: about 1.2 eggs, nearly all of
it from #1. With #1 lost, the six left add up to about 0.4.

### 1. S6 to S7 has a shallow buffer (Link, 80%)

**Result: claim 11 (#25) lost.** Its detector said true on both truth
runs and 69 of 69 on worlds/lossy. Either the queue is background, or
the claim runs differ from our worlds (a deeper queue, the cameras out
of step).

- **Seen:**
  - **Drops:** S6 port 2 (toward S7) refuses 4,699 packets in run 2 and
    3,467 in run 1. The worst second is 20 s in both runs.
  - **The link is lightly loaded:** it averages 1.7 Mbit/s and peaks at
    2.1 Mbit/s, out of 10.
  - **Nothing else drops like this:** no other link drops unless it's
    near full. The only other dropping link is S12 to S13, the breathing
    link, at 96% peak. S3 to S8 peaks at 56% and drops nothing.
  - **The queue is about half the normal size:**
    - S6 to S7 never queues past 15.05 ms of keepalive p99 in run 2
      (8.65 ms in run 1). At 10 Mbit/s, 15 ms is about 19 packets of
      1,000 B.
    - S12 to S13 queues to about 80 ms at 4 Mbit/s before dropping, which
      is about 40 KB.
    - A 40 KB queue on S6 to S7 would allow about 32 ms of delay before
      dropping.
  - **One camera starves, and it's a different one each run:** both
    cameras take S6, S7, host in both runs. One gets about 1/3 through
    and the other gets everything:
    - Run 2: Cam-A gets 2,122 of 6,786 through.
    - Run 1: Cam-B gets 40 of 123 pkt/s through.
- **Reading:**
  - The likely mechanism is a per-link queue cap (`[[harness.queue]]` in
    our world model) plus two cameras bursting at the same moments.
  - The camera whose burst arrives second finds the queue full every
    time.
  - The seed decides which camera that is, so the egg is the link, not a
    camera.
- **Against:**
  - The cameras might burst hard enough to overflow a normal buffer. A
    normal buffer would let delay reach about 32 ms first, though, and
    here it stops at 15 ms.
  - It could be a policer rather than a queue. A detector keyed on drops
    at low load catches either.
- **Claim:** start from the drafted egg 29 claim (#25, "lossy hop"),
  reworded as "S6 to S7 drops while lightly loaded":
  - **Key on:**
    - DROPS on S6 port 2 in every 10 s window.
    - That port's load far below its capacity.
    - Optionally, its delay p99 staying well below S12 to S13's.
  - **Don't key on** either camera.
  - **Near-miss risk:** the same buffer on another link (pin the port),
    or only part of the run (require every window).

### 2. Both Syncs start at 19 s (Customer, 15%)

- **Seen:**
  - Sync (10.23.92) and Sync (10.45.163) send nothing before 19 s.
  - After that, each sends a burst of 46 to 57 packets every 4 s.
  - Their peers (c56, c57) send their first ACKs at 20 s.
  - Run 1 is the same, to the second.
- **Against:**
  - Both instances do it, which looks like the preset rather than a
    one-customer egg.
  - None of the plant kinds is a late start.
  - It's the same kind of evidence as Mapper's TTL probing (C3, lost).
- **Claim:** only if claims are left over. If we do claim it, key on the
  4 s rhythm starting late, not on a prefix.

### 3. Home users' UDP, 15 to 29 s (Traffic, 10%)

- **Seen:**
  - 64 B UDP at about 2,500 pkt/s from 15 to 29 s.
  - Run 1: about 2,275 pkt/s in the same window.
  - Only its first packet, at 14 s, is unnumbered; every packet after it
    carries a sequence number.
- **Against:**
  - Numbered packets mean a configured app. A planted `side_flow` is
    unnumbered.
  - C7 (all UDP into S2) won nothing. The likeliest reason is that this
    is background traffic, not that the detector was too broad.
- **Hindsight:** this rule would have given C7 about 15% beforehand.
- **Claim:** don't re-claim with a narrower detector.

### 4. The 13-14 delay as a Link egg of its own (Link, 5%)

- **Seen:** C8's detector (25 ms both ways on 13-14) won Traffic: The
  shuffle.
- **Against:**
  - If the delay were also a separate Link egg, it would say yes and no
    in exactly the same claim runs as The shuffle. When C8 matched, the
    server named The shuffle.
  - A second claim on the same signal will most likely match The shuffle
    again.

### 5. Akamai users' connection churn (Traffic, 5%)

- **Seen:**
  - Eight Akamai users hosts each open a connection to a new Akamai
    server every few seconds, all run. That's 4 to 10 servers per host,
    about 30 in all.
  - Each Akamai server answers two users about 22 s apart.
- **Against:**
  - Run 1 has the same hosts with nearly the same counts (9 against 10).
  - No host reaches more than 3 new destinations in any 5 s, far short
    of a scan.
  - It looks like clients spreading over a pool of servers.

### 6. Fastly to 120 Home users in 0 to 3 s (Traffic, 3%)

- **Seen:** 120 destinations in under 5 s, which passes the practice
  scanner's threshold of 50 in 5 s.
- **Against:**
  - It's one server answering the 155 clients that contacted it at the
    start.
  - Run 1 has the same burst (98 destinations in 3 s).
- **Claim:** none. A scan detector has to exclude this burst or it will
  false-positive on it.

### 7. One camera losing 2/3, read as a Customer egg (Customer, 3%)

- **Against:**
  - The losing camera changes between runs (Cam-B in run 1, Cam-A in
    run 2). A Customer egg would hit the same customer in every truth
    run.
  - The loss is explained by #1.

### Background (under 2%)

- **Periodic senders:**
  - Netflix live: 3 s on, 1 s off.
  - Fortnite player: 4 s on, 1 s off.
  - Amazon shoppers: a 16 s cycle.
  - Dropbox: 2 s on, 4 s off.
  - Steam: bursts at 12 to 15 s and 28 to 31 s.
- **Packet sizes:** no sender's packet size changes partway through a
  flow.

### Outside these categories

- **One-way keepalive silences at S7 and S2, 0.1 to 6.3 s:**
  - Run 1 shows them at the same switches and the same times.
  - That fits a startup effect at S7, the switch with the most hosts,
    better than a planted `keepalive_gap`.
  - If it is an egg, it's a Failure egg: about 5%.

## Calibration

The same rules, applied to the 9 claims sent before these odds were
set, and to C11, sent after:

| Claim | Kind of evidence | Odds these rules give | Result |
|---|---|---|---|
| C1: S5 goes down and comes back | Physical; every neighbour agrees | 95% | Won egg 20 (Failure) |
| C2: S2 to S1 is 30 ms, one way only | Physical; one link, every window | 90% | Won egg 14 (Link) |
| C4: 0-1 and 10-11 go down together | Physical; both ends of both links | 90% | Won egg 19 (Failure) |
| C5: 12-13 capacity steps | Physical; LINKS, DROPS and delay agree | 90% | Won egg 15 (Link) |
| C6: 1-6 flaps | Physical; both ends | 90% | Won egg 18 (Failure) |
| C8: 13-14 is 25 ms both ways | Physical, but a long link could just be the topology | 70% | Won egg 10 (Traffic), not the egg we aimed at |
| C9: Login stops at 18 s | One-off; same second in both runs; the other Login keeps going | 75% | Won egg 17 (Failure) |
| C11: S6 to S7 shallow buffer | Physical; same port in both runs; nothing normal reproduces it | 80% | Lost |
| C3: Mapper's low TTL | A customer doing its job | 15% | Lost |
| C7: UDP into S2, 15 to 29 s | Numbered app traffic | 15% | Lost |

**What the comparison shows:**
- **The rules hold up:**
  - Totals: they predict 7.1 wins from these 10 claims; we got 7.
  - 7 of the 8 claims above 50% won (C11 lost), and both at 15% lost.
  - C11 is the first physical anomaly to lose. With it, the top end
    no longer looks underconfident.
- **Why #1 stays at 80%:** nine claims are too few to tune on, so it
  keeps a discount for detector framing rather than getting the full
  90%.
- **Run 1's "High that it happened" didn't predict wins:** it was on both
  losses as well as the wins. What predicted a win was "nothing normal
  produces it", and that's what the odds above measure.
- **Categories are unreliable:** 2 of the 7 wins came in a different
  category than we aimed for:
  - C8: aimed at Link, won Traffic.
  - C9: aimed at Customer, won Failure.

  So treat the category column above as a guess, and don't drop a
  candidate because its category looks full.

## What this means for run 3

**Current confirmed position, after claim 16:**
- 11 eggs won, **108 points**, 16 of 30 claims used.
- **9 eggs remain: 2, 3, 4, 5, 6, 8, 9, 11, 13.**
- Remaining difficulty counts: **1 easy, 5 medium, 3 hard**; the remaining
  IDs have not been assigned difficulties.
- The screenshot matches the already archived claim-16 reply; it is not
  an additional attempt. See [SUBMITTED](../../../submissions/SUBMITTED.md)
  and [EGGS_LEFT](../../../submissions/EGGS_LEFT.md).

**What category ordering would imply (not a published rule):**

The confirmed categories are Customer: 1; Traffic: 7, 10, 12;
Link: 14, 15, 16; Failure: 17, 18, 19, 20. If the IDs form contiguous
blocks in that order:

| Remaining IDs | Possible category under that assumption |
|---|---|
| 2–6 | Customer or Traffic; the boundary before 7 is unknown |
| 8, 9, 11 | Traffic |
| 13 | Traffic or Link; the boundary between 12 and 14 is unknown |

That leaves **at most one Link egg**, and no Failure eggs, under the
ordering assumption. A 1–6 Customer / 7–12 Traffic / 13–16 Link grouping
is plausible but not established. The old suggestion that 11–13 and 16
could all be remaining Link eggs is obsolete: 12 is confirmed Traffic
and 16 is already won. Prioritize discriminating customer/traffic
measurements without treating guessed categories as a reason to exclude
a candidate.

**Logger additions, most likely to pay off first:**
- **Repeated sequence numbers per flow:** reveals `echo` (every packet
  sent twice).
- **Highest TTL per port per window:** the current record keeps only the
  lowest, so it can't see a customer starting above 64 (`ttl_start`).
- **Each customer's send rate against its own losses:** reveals a sender
  that doesn't back off (`law`). Only customers crossing S6 to S7 or
  S12 to S13 lose packets, so the losses must be counted per flow.
