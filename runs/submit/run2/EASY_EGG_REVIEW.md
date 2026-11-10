# Remaining easy egg: review after claim 14

The complete feedback supplied on Nov 5 confirms 92 points and 14 claims.
Easy wins are Egg 1 (Netflix side channel), Egg 7 (The traceroute), and Egg 17
(The hung server). Exactly one easy egg remains; its ID and category are not
published. Do not assign a difficulty to a candidate before its score delta.
The hashmap / Home-users UDP lead is excluded from this review at user request.

## Strongest fresh lead: Fortnite player's five-second interruption and catch-up

Raw run2 endpoint records identify `10.42.152.200/32` at S2. Its data is UDP,
200 bytes per packet. All 39 S2 traffic seconds are present. Reconstructing
sparse counters with the logger's normal ten-second refresh semantics gives:

| Seconds | Packets in each second | Total |
|---|---|---|
| 0–4 | 0, 94, 47, 47, 47 | 235 |
| 5–9 | 0, 94, 47, 46, 46 | 233 |
| 10–14 | 0, 94, 47, 47, 47 | 235 |
| 15–19 | 0, 93, 47, 47, 47 | 234 |
| 20–24 | 0, 94, 47, 47, 47 | 235 |
| 25–29 | 0, 94, 47, 47, 47 | 235 |
| 30–34 | 0, 94, 46, 47, 47 | 234 |

Silence occurs at 0, 5, 10, 15, 20, 25, 30, 35 seconds. Every following second
has about twice the ordinary rate. First-second counts include the one
unnumbered 200-byte data packet but exclude the zero-byte announcement.
The regular Fortnite /24 at S2 continues sending throughout these intervals.
These are held-counter estimates; individual seconds can be off by rounding
and the reporting threshold. The zero/double pattern is present in explicit
updates as well as the reconstructed series.

Run1 does not separately identify this /32. Its aggregate S2 UDP nevertheless
has the same five-second dip/excess before the unrelated later UDP burst:

| Seconds | Aggregate S2 UDP packets per second |
|---|---|
| 0–4 | 309, 383, 344, 346, 343 |
| 5–9 | 307, 382, 346, 343, 344 |
| 10–14 | 307, 384, 343, 345, 347 |

That supports persistence across runs, not independent proof of the run1
source identity. In run1 the dip/excess is roughly 37 packets; in run2 the
identified component has a roughly 47-packet dip/excess.

Interpretation: a periodic interruption followed by catch-up is a better
candidate description than the older notes' simple 4-s-on/1-s-off label.
Ordinary fixed-rate on/off demand removes traffic during the off interval;
it does not itself double the next second's offered rate. The observations
fit buffered hold-and-release, but also an explicitly scheduled double-rate
burst. One-second counters cannot establish burst width, packet creation
time, sequence continuity, or where any buffering occurred. No claim win or
particular hidden mechanism is established.

A focused detector investigation should count this shape per identifiable
source/host port, with 100-ms bins and sequence continuity where available.
Controls should include a true one-second pause without catch-up, permanent
rate changes, a single interruption, another source with the same rhythm,
ordinary on/off traffic, packet loss, missing telemetry, and shifted phase.
Do not use the literal IP address or assume a hidden duration threshold.

## Other simple behaviors checked

- Both Syncs at S1 have no data in seconds 0–18, then burst around 20, 24,
  28, 32, 36. The leading packet is recorded in the preceding second.
  They are present from startup, but that does not show whether they were
  supposed to send earlier. A delayed periodic workload remains an equally
  simple explanation. Lower priority than the Fortnite catch-up pattern.
- Netflix live, the Amazons, and the Dropboxes have regular on/off patterns.
  No additional isolated long pause was found among the known run2 senders.
  S10/S11's missing startup seconds were excluded, not treated as silence.
- Prime member is steady 200-byte TCP while shoppers are bursty 1000-byte
  TCP. This is a useful identity distinction, not by itself an anomaly.
- All observed initial inter-switch capacities are 10 Mbps. Run1 supplies the
  capacities missing at S2/S10/S11 in run2. Baseline keepalive delays are
  about 0.55 ms except the already observed 1–2 and 13–14 links. No fresh
  simple static slow-link candidate emerged. This does not exclude host-link
  behavior or unmeasured effects.

## Relation to the won easy eggs

The three easy wins each isolate a persistent or repeated, identifiable
behavior: Netflix's smaller extra TCP stream, Mapper's ordered TTL ladder,
and Login's application stop with the endpoint still responsive. That favors
examining the Fortnite player's repeatable one-source pattern, rather than
another network-wide congestion statistic. It does not establish that this
candidate is the fourth easy egg.

Reproduction in this session: `/tmp/easy-customer-audit.py` decoded both logs
with `scripts/stress-check.py` and its `filled` implementation; full customer
silence series are in `/tmp/easy-customer-audit.json`. Link checks are in
`/tmp/easy-link-audit.py`. No detector was submitted and no new egg is recorded.
