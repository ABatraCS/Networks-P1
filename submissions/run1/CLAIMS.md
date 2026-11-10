# Truth run 1: potential claims

Each thing truth run 1's log shows that might be an egg: what supports
it, what to check before writing a detector, and what the log can't
tell us. Read from `team.log` with `print --detail` and the LINKS,
LATENCY and DROPS records joined per directed link. FINDINGS.md has
the raw observations; this file ranks them as claims.

Won so far (2 of 30 claims used, 24 of 200 points):
- **Egg 20, The rebooting switch**: S5 down from 30.9 to 36.0 s
  (claim-s5).
- **Egg 14, The one-way slow link**: S1-S2, 30 ms one way and 2 ms the
  other (claim-asym12).

Egg names and numbers for the rest are unknown. The practice eggs
(21 The broken link, 22 The long pause, 23 The scanner) are the only
other names we have. 20 eggs in all: 4 easy, 9 medium, 7 hard.

## Ranked

| # | Candidate | Where, when | Likely category | Confidence |
|---|---|---|---|---|
| 1 | Two links down together | 0-1 and 10-11, 21.9 to 30.0 s | Failure | high |
| 2 | Flapping link | 1-6, 5.9 to 19.6 s | Failure / Link | high |
| 3 | Traceroute | Mapper at S4, all run | Traffic | high |
| 4 | UDP flood | into S2, 15 to 29 s | Traffic | high |
| 5 | Late starter | Sync at S1, silent until 19 s | Customer | medium |
| 6 | Sender stops for good | untracked TCP at S8, from 18 s | Customer | medium |
| 7 | Lossy hop, link not full | Cam-B, S6 to S7, all run | Link / Customer | medium |
| 8 | Slow link both ways | 13-14, 25 ms each way | Link | medium |
| 9 | Periodic burst at line rate | untracked TCP S7 to S12, 12-15 s and 28-31 s | Traffic | low |
| 10 | Saturated link | S12 to S13, all run | Link | low |
| 11 | On/off live stream | Netflix live, 2 s on, 2 s off | Customer | low |
| 12 | Fan-out that looks like a scan | Fastly at S7, 98 destinations in 3 s | Traffic | low (likely background) |

---

## 1. Two links down together: 0-1 and 10-11, 21.9 to 30.0 s

**Supports**
- SILENT at both ends of both links at 21.9 s; HEARD at 30.0 s and
  30.1 s.
- Four ends all go quiet within the same 100 ms tick, and they recover
  together, so this is one event.
- It is a different pattern from S5 down, which took all three of S5's
  links at once.

**To investigate**
- Whether this is one egg (two links cut at once, e.g. a shared fibre)
  or two separate broken-link eggs that happen to coincide.
- Whether 0-1 and 10-11 share anything else in the world file
  (a common conduit, the same failure time in a grid practice world).
- Run the egg 21 detector on run 1's log and see if it fires. It was
  written for one link.
- Whether the keepalive counts for these four ports fall to 0 in the
  22-30 s windows (only even windows are logged).

**Lacking**
- Odd-second LATENCY windows: lost when the log filled.
- Load on 0-1 and 10-11 just before 21.9 s, to rule out congestion.
  LINKS has it, but this has not been checked.
- Whether traffic rerouted around the cut. ROUTES has it, but this
  has not been checked.

## 2. Flapping link: 1-6, 5.9 to 19.6 s

**Supports**
- Four silences of 1,702 ms each, at both ends, about every 4 s.
- MINTTL shows nothing crossing 1-6 in the 7, 11, 15 and 19 s windows.
- Unknown data from S7 reroutes via S2 S1 S0 S5 S10 S11 in exactly
  those seconds (6, 7, 9-11, 13-15, 17-19 s).
- It settles after 19.6 s.

**To investigate**
- The flap period and the down time, precisely: 1,702 ms down, every
  4 s. Is that the egg's own setting?
- Whether "flapping" is its own egg, or the broken-link egg with a
  repeat setting.
- A detector rule: at least 3 silences on one link, at both ends, with
  a regular period. Then a near miss: a single outage.

**Lacking**
- Silence durations under ~0.8 s give no SILENT record at all. A
  faster flap would look different, or not show.

## 3. Traceroute: Mapper at S4

**Supports**
- Mapper (10.20.220.0/24, tracked as c10) sends 20 UDP packets a second
  of 64 B, all run, toward "Mapper's target" (10.23.169.0/24).
- Only 10-14 of the 20 reach a host each second. The rest expire on
  the way.
- MINTTL: packets arrive with TTL 0 at S4 from its host, at S3 from
  S4, at S2 from S3 and at S7 from S2. That is a TTL ladder,
  1, 2, 3 ..., along Mapper's route S4 S3 S2 S7.
- The customer is named "Mapper".

**To investigate**
- Whether the TTL ladder repeats on a cycle, and how long a cycle is.
- What a non-egg run looks like. Ping (S1 to S2) is also 20 pkt/s of
  64 B UDP, and is the near miss. Check MINTTL on its route has no
  TTL-0 arrivals (not yet checked).
- Is the rule "TTL 0 seen on 2 or more consecutive hops of one
  customer's route" enough?

**Lacking**
- MINTTL is per port, not per customer. Attributing TTL 0 to Mapper
  rests on its route being the only one through those ports at low TTL.
- The claim build has no `ttl` feature (24 KB cap), so a claim
  detector needs MINTTL put back into the claim log, or a cheaper
  signal such as the delivered/sent ratio.

## 4. UDP flood into S2, 15 to 29 s

**Supports**
- Untracked UDP entering at S2 jumps from ~275 to ~2,275 pkt/s for
  exactly 15 s, at ~60-90 B a packet (normal is ~194 B).
- It shows in LINKS too: S2 to S7 carries 1.0 Mbit/s more, and UDP
  leaving to hosts at S7 rises by 1.0 Mbit/s for the same 15 s.
- The edges are sharp: on at 15 s and off at 30 s.

**To investigate**
- Who sends it: S2 holds Home users (155 hosts), Akamai users,
  Cloudflare users and Fortnite (10.42.152). All are untracked except
  Cloudflare users. The small packets fit Fortnite or a DDoS swarm.
- Who receives it at S7, and whether one destination gets it all
  (DDoS) or many do.
- Whether PAIRS shows a burst of new sources at 15 s (many senders) or
  none (an existing flow speeding up).

**Lacking**
- Per-customer counters for anyone at S2 but Jane Street and
  Cloudflare users. Everyone else is "unknown".
- Destination addresses. TRAFFIC has only customer buckets.

## 5. Late starter: Sync at S1, silent until 19 s

**Supports**
- Sync (10.23.92.0/24, c13) sends one packet at 0 s, then nothing until
  19 s.
- From 19 s it sends 47 packets of 1,000 B every 4 s (19-20, 23-24,
  27-28, 31-32, 35-36 s), all acked at S6.
- The other Sync prefix (10.45.163.0/24, untracked) also shows PAIRS
  activity only from 0 to 20 s.

**To investigate**
- Whether this is "the long pause" (practice egg 22): a customer silent
  for a long stretch, then back. The pause here is 0-19 s, at the start
  rather than mid-run. Check how the practice egg 22 runs place their
  pause.
- Run the egg 22 detector on run 1's log.
- Whether the 4 s beacon from 19 s is the egg itself (periodic
  beaconing) and the quiet start is incidental.

**Lacking**
- Whether Sync was meant to send during 0-19 s. With no baseline run
  we can't tell "paused" from "starts late by design".

## 6. Sender at S8 stops for good at 18 s

**Supports**
- Untracked TCP at S8: 25 pkt/s of 100 B from 0 to 17 s, then zero to
  the end.
- PAIRS puts Login hosts (10.11.92.0/24, untracked) at S8, sending
  100 B like the tracked Login at S7.

**To investigate**
- Whether this is a "customer leaves" or "long pause" egg that never
  resumes before 39 s.
- Whether the tracked Login (10.22.59.0/24 at S7) changes at 18 s too.
  It does not appear to.

**Lacking**
- Login (10.11.92) has no counters of its own. The stop is seen only in
  S8's unknown bucket, so another S8 sender could be mixed in.

## 7. Lossy hop: Cam-B, S6 to S7, link not full

**Supports**
- Cam-B (S6 to a host at S7, one hop) sends 123 pkt/s of 1,000 B and
  gets exactly 40/s delivered every second (1,671 of 5,105 KB).
- S6's port toward S7 refuses about 84 customer packets a second,
  3,467 in all.
- S6 to S7 carries a flat 1.57-2.07 Mbit/s of a declared 10. The
  keepalive delay stays at the 0.55 ms floor, so there is no queueing
  delay.
- Keepalives on S6 to S7 go missing: 0-9 of 10 a window.
- Cam-A (untracked, the same hop) seems to get through intact
  (FINDINGS.md), which argues against a capacity cap.

**To investigate**
- A shallow output queue on S6 to S7, with Cam-B sending in bursts.
  That fits refusals with no delay. Check `[[harness.queue]]` options
  in the simulator source.
- Whether Cam-A's delivery is really intact. It is untracked, so this
  rests on the link total adding up.
- A Customer reading ("the bursty camera") against a Link reading
  ("the shallow buffer"). Which one is the egg decides which
  near-misses the detector must reject.

**Lacking**
- Sub-second timing: a per-second log can't show bursts.
- Per-flow counters for Cam-A.

## 8. Slow link both ways: 13-14, 25 ms

**Supports**
- Keepalive delay on 13-14 is 25.05 ms in both directions in every
  logged window. Every other link reads 0.55 ms, apart from S1-S2.
- The link carries almost nothing (0.42 Mbit/s one way, 0 the other),
  so this is not queueing.
- The delay isn't distance. In fibre (~200,000 km/s), 25 ms is
  ~5,000 km. The detour S13 S8 S9 S14 is three hops at 0.55 ms, so
  1.65 ms, or ~330 km at most. No direct cable is 15 times longer
  than the detour between the same two switches, so the delay looks
  injected. S1-S2 (egg 14) fails the same check: 30 ms (~6,000 km) and
  2 ms (~400 km) direct, against 1.65 ms via S7 and S6.
- The 0.55 ms floor is itself not all wire: putting 64 B on a
  10 Mbit/s link takes 0.05 ms, plus any per-hop processing. The real
  detours are shorter still.

**To investigate**
- Whether this is its own egg ("the long-haul link") or just how the
  world sets 13-14's delay. Egg 14 was the one-way case. A symmetric
  slow link is a natural sibling egg.
- Claim cost: the egg 24 detector already reads per-link delay
  against load. A variant for "both directions above X ms on any one
  link" is small.

**Lacking**
- A second truth run to see whether the slow link stays on 13-14 or
  moves. A fixed delay on one link may be topology, not an egg.

## 9. Periodic burst at line rate: S7 to S12

**Supports**
- Untracked TCP entering at S7 rises by 8.5 Mbit/s for 4 s every 16 s
  (12-15 s and 28-31 s). The same amount leaves to a host at S12.
- S7 to S12 sits at exactly 10.00 Mbit/s in those seconds, with zero
  drops. p50 delay rises from 0.55 to 2.5-3.5 ms.
- PAIRS: the only S7 customers with a peer at S12 are Steam
  (10.40.113) and Amazon (shoppers) (10.27.6, 10.36.149).

**To investigate**
- Which of Steam or Amazon (shoppers) it is. A 4 s bulk transfer every
  16 s fits a Steam download.
- Whether the 16 s cycle is an egg ("the periodic bulk transfer") or
  background workload. FINDINGS.md leans background.

**Lacking**
- Per-customer counters for Steam and Amazon. PAIRS can miss
  connections.

## 10. Saturated link: S12 to S13

**Supports**
- Averages 6.3 Mbit/s and peaks at 9.5 Mbit/s. S12 refuses packets
  in 24 of 39 s, 2,361 in all.
- p99 keepalive delay reaches 60-80 ms; only 4-6 of 10 keepalives
  arrive in the worst windows.
- Backup (31.7 MB of TCP, S12 to S13) is most of the load.

**To investigate**
- Whether this is an egg ("the elephant flow", "the congested link")
  or just Backup being the biggest sender. A TCP flow filling its
  bottleneck is normal.

**Lacking**
- A baseline: what S12 to S13 carries in a run without the suspected
  egg.

## 11. On/off live stream: Netflix live

**Supports**
- Netflix live (10.17.72.200/32, c8) sends 234 pkt/s for 2 s, then
  nothing for 2 s, all run (on at 0-1, 4-5, 8-9 ... s). Every packet is
  delivered and acked.

**To investigate**
- Whether a "live" stream with regular 2 s gaps is an egg (stalling)
  or how the workload models segments.

**Lacking**
- Any other Netflix live run to compare.

## 12. Fan-out like a scan: Fastly at S7

**Supports, as a scan**
- Fastly's one host opens 98 destinations within 3 s.

**Against**
- They are replies to 155 Home users hosts who each opened one
  connection to Fastly first. This is one server with many clients.

**To investigate**
- Make sure the egg 23 scanner detector does not fire on this. It is
  the main near miss for any scanner claim.

## What the log is missing, across all claims

- **Customer coverage.** Only the lowest 15 prefixes by address are
  tracked; 38 others, about half the bytes, share "unknown". Most
  Traffic and Customer candidates (4, 6, 9) can't be pinned to a
  customer.
- **Odd LATENCY windows.** The log filled at 64,509 B. LATENCY came
  last and kept only the even windows, up to 32 s.
- **S7's own link records.** S7, the logging switch, is over its
  controller budget. It logs 79 false silences toward S6, S8 and S12,
  so a link-failure detector must ignore one-sided silences at S7.
- **Sub-second detail.** Bursts, queue depth and exact flap times are
  per-second at best.
- **Destinations.** TRAFFIC has customer buckets, not addresses. Only
  PAIRS (new connections, and it can miss some) has real addresses.
- **The claim log is 24 KB, not 64 KB.** LINKS, ROUTES and MINTTL are
  truth-run features. A claim detector can rely only on what the claim
  build logs.

## Suggested order for claims

1. 0-1 and 10-11 down: run egg 21's detector on run 1, then adapt.
2. 1-6 flapping.
3. Mapper traceroute: needs a claim build that keeps MINTTL, or a
   delivered-ratio rule.
4. UDP flood at S2.
5. 13-14 slow both ways: cheap after egg 24.
6. Sync late start: run egg 22's detector first.
