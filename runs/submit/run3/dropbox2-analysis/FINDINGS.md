# Dropbox-2: fixed attempt budget, variable retries

Investigated November 8, 2026. **The count is real, but the repeat percentage
is not the loss percentage.** The strongest current explanation is a small
periodic sender sharing the already-won breathing link with Backup, with
retries amplified by changing delay. These observations alone do not establish
a separate customer egg or identify its congestion-control law.

## What the raw truth-3 counters actually say

Dropbox-2 is `10.5.178.51`, attached to **S12 p106**. Its named peer is
`10.47.124.40`, **S13 p102**. Truth 1/2 observed the pair and forward route
S12 p2 → S13 p1 → peer, with ACKs returning directly S13 → S12. Truth 3
confirms host attachments and endpoint counts, but has no complete route
history. Its sparse pair inventory does not recover this pair: do not pretend
that it independently proves one flow or one destination.

These are differences of cumulative port counters, not held estimates.
Source and peer snapshots have identical timestamps at every cutoff, nominal
second + **2.001984 ms**. Repeats use the same source cutoff. The first row
uses initialized-zero repeat state; subsequent rows difference explicit records.
All traffic volumes below exclude the one zero-byte startup announcement.

| Nominal window | Source data attempts | Equal / below previous maximum | Repeat observations | Offered at peer / ACKs back | Endpoint shortfall | All S12→S13 queue refusals |
|---|---:|---:|---:|---:|---:|---:|
| 0–4 s | 210 | 0 / 14 | 6.7% | 180 / 180 | 30 (14.3%) | 123 |
| 4–8 s | 0 | 0 / 0 | — | 0 / 0 | 0 | 252 |
| 8–12 s | 210 | 1 / 45 | 21.9% | 180 / 180 | 30 (14.3%) | 236 |
| 12–16 s | 210 | 8 / 67 | 35.7% | 179 / 179 | 31 (14.8%) | 311 |
| 16–20 s | 0 | 0 / 0 | — | 0 / 0 | 0 | 169 |
| **20–24 s** | **210** | **65 / 116** | **86.2%** | **163 / 163** | **47 (22.4%)** | **271** |
| 24–28 s | 210 | 27 / 58 | 40.5% | 168 / 168 | 42 (20.0%) | 134 |
| 28–32 s | 0 | 0 / 0 | — | 0 / 0 | 0 | 285 |
| 32–36 s | 210 | 1 / 14 | 7.1% | 196 / 196 | 14 (6.7%) | 238 |
| **Total** | **1,260** | **102 / 314** | **33.0%** | **1,066 / 1,066** | **194 (15.4%)** | **2,019** |

The drop column uses whole-second bins; endpoint cutoffs are about 2 ms later.
It counts all non-report queue refusals on that port, including Backup and
control traffic. **There are drops even in every window when Dropbox-2 is
silent.** They cannot all be assigned to this sender.

The packet counts independently agree with byte-derived counts: at 36 s,
source ingress is 1,261 packets / 1,260,000 B including the announcement;
source egress is 1,067 packets / 42,640 B including the announcement. Dedicated
ACK counters show zero source-ingress ACKs, 1,066 returned ACKs, and 1,066
peer-generated ACKs. Per-window ACK counts above use bytes / 40, supported by
those final class counters and the public receiver behavior. They are not a
per-window explicit ACK-class series.

The receiver ACKs **every numbered copy**, including duplicates. Therefore
1,066 ACKs establish receipt of 1,066 attempts, not 1,066 unique sequences.
No return-ACK deficit appears at the aligned cutoffs. Forward loss/delay is a
stronger explanation than persistent reverse-path loss. The endpoint shortfall
is not a packet-ID loss ledger, although the independently observed queue
refusals strongly support real forward loss.

## Why 86% repeats can coexist with a 22% shortfall

The logger keeps one maximum sequence number **per host ingress port**, across
all sources/protocols/flows using that port. For Data packets with nonzero Seq,
it increments `equal` if Seq equals that maximum, `below` if smaller, otherwise
advances the maximum. It does not remember the set of previously seen sequences.
Seq 0 is skipped. Counter state persists across address-discovery generations.

For one ordinary monotonic sender observed from startup, equal/below observations
are compatible with retries. But multiple sequence streams, resets, or synthetic
plant sequence values can produce the same result. The hidden sender's internal
state is unavailable. In particular, **210 − 181 = 29 is not measured unique
goodput**: retries of older data can be its first successful delivery.

The public `FlowEngine` supplies a concrete retry mechanism:

1. A sender paces attempts at `min(demand, law_rate)`.
2. A timed-out sequence enters a retry queue. The next pacing slot sends a
   retry before considering new data; it does not add an extra pacing slot.
3. The timeout is `max(2 × smoothed RTT, 1 ms)`, initially 100 ms.
4. Delay can rise after a short RTT has been learned. A packet can time out
   before its first copy or ACK arrives, causing another copy of the same data.
5. The public engine records the most recent transmission time for a sequence.
   Its smoothed-RTT update also accepts samples after retransmission, although
   its separate minimum-path-RTT logic excludes them. An ACK for an older copy
   can therefore look like a short RTT since the newest copy and sustain
   premature retries. There is no exponential timeout backoff in this path.

This is checked against `src/flow.rs`, not assumed from real TCP. That file and
`src/app.rs` are unchanged relative to the truth logger's documented build commit
`bc1c79a`; this does not establish the server's exact hidden-world configuration.

Under the **single monotonic stream** assumption, 416 old-sequence observations
among 1,260 attempts imply at most 844 distinct sequences attempted. Receiving
1,066 copies then requires at least **222 duplicate deliveries** over the whole
capture. This is a conditional bound, not a directly logged duplicate counter.
It is one reason not to interpret repeats as a direct tally of dropped packets.

## A reproducible ordinary mechanism produces the spike

`flow-control.rs` drives the actual public engine with a 0.84 Mbit/s demand,
1,000-byte packets, 2 s on / 4 s off, first on at 2 s. It schedules receiver
ACKs and counts actual retries and unique deliveries independently of the
logger. The delay model is prescribed, not a queue simulation or recovered
truth world. Slow forward delay applies at phases [3,7) of each 8 s period;
ACK return delay is 1 ms. Loss controls drop every fifth attempt.

| Mechanism control | Attempts in 20–24 s | Actual retries | Forward drops | Result |
|---|---:|---:|---:|---|
| Fixed sender, 1 ms forward delay | 210 | 0 | 0 | Clean baseline |
| Same, 20% forward loss | 210 | 42 (20.0%) | 42 | Retries replace new data in a fixed budget |
| **Same, delay switches 1→80 ms** | **210** | **186 (88.6%)** | **0** | Delay alone can create the apparent 86% problem |
| Same switching delay + 20% loss | 210 | 189 (90.0%) | 42 | Loss and premature retries combine |
| Switching delay, timeout floor 200 ms | 210 | 0 | 0 | Raising timeout removes the spurious retries |
| Constant 80 ms delay throughout | 210 | 0 | 0 | A learned, stable delay differs from a sudden rise |
| Switching 19→80 ms forward delay | 210 | 103 (49.0%) | 0 | Both equal (17) and below (86) counts occur |
| AIMD, 2 ms RTT, 20% loss | 210 | 42 | 42 | Attempt rate can stay fixed even with AIMD |
| AIMD, 20 ms RTT, 20% loss | 105 | 21 | 21 | Effective backoff halves attempts in this control |

All **10 controls / 90 windows** passed the checks in `check-controls.py`; the
additional high-initial-ceiling AIMD case also keeps 210 attempts. These are
same-author mechanism experiments, not detector tests or independent hidden-world
reconstructions. The 88.6% result is not a fit to the individual truth packets;
its equal/below breakdown differs from truth. It establishes sufficiency of an
ordinary explanation, not the exact cause of each of the 181 observations.

Why AIMD can look fixed here: its public minimum rate is one packet per RTT.
At a 2 ms RTT that is 4 Mbit/s, above the 0.84 Mbit/s application demand. Rate
changes above demand cannot change the transmitted volume. At 20 ms the floor
is 0.4 Mbit/s and the reduction becomes visible. Therefore **unchanged attempt
volume does not identify `Law::Fixed` or prove a sender ignores congestion**.

## How the breathing link and the other truth runs fit

Truth 1/2 show two occupied seconds every six seconds, starting at 2 s:
2–4, 8–10, 14–16, 20–22, 26–28, 32–34. This is a better-supported interpretation
than “four seconds on”: the 4 s snapshots happen to contain one whole burst.
Truth 3's old-sequence increments occur in the same occupied seconds, and its
4 s attempt totals fit this pattern; they cannot independently prove uniform
spacing within each burst.

| Evidence | Truth 1 | Truth 2 | Truth 3 |
|---|---|---|---|
| Source volume in each complete burst after 8 s | 141 explicit TCP attempts per 2 s burst | 175 per 2 s burst; also 175 in first burst | 210 per active 4 s counter window |
| Source rate during occupied seconds | 70–71 attempts/s | 87–88 attempts/s | 105/s **if** the observed 2 s burst shape persists |
| Peer attempts in bursts starting 8,14,20,26,32 s | 139,113,110,79,136 | 168,140,123,120,146 | 180,179,163,168,196 in corresponding 4 s windows |
| S12→S13 non-report queue refusals, 0–39 s | 2,361 | 2,307 | 2,323 |
| Direct sequence-repeat counters | Not available | Not available | 102 equal + 314 below through 36 s |
| Direct full inter-switch load series | Available | Available | Unavailable |

The older source entries used in this comparison are explicit, not carried
values. Truth 1 lacks the source's second-3 record, so its first burst total
is **unknown**, not 71. Older receive/ACK attribution differs by logger version:
run1 tags peer traffic with the sender customer, run2 with the local peer.
The audit retains switch, name, class, direction and explicit-update status.
These rate changes are compatible with different offered loads, but the logs
alone do not establish the submitted load-scale settings.

Truth 1/2's S13 p1 receive rates show recurring approximately 4 Mbit/s phases
[3,7), [11,15), [19,23), [27,31), versus roughly 8–9.6 Mbit/s in many high
seconds. They are received rates, not direct measurements of changing capacity.
The already-won breathing-link claim supplies additional attribution evidence.
Run3's keepalives independently show recurring delay: in the one-second window
ending at 21 s, S12→S13 p50 is **74.29 ms**, p99 **80.17 ms**; ending at 22 s,
p50 **42.93 ms**, p99 **78.81 ms**. Reverse-direction p99 in both windows is
**0.62 ms**. Keepalive delay is one-way sampled link delay, not this flow's RTT.

The 20–22 s sender burst falls entirely inside a slow phase; the 8–10 and
32–34 s bursts fall in high phases. The phase relationship explains why retry
pressure can peak at 20–24 s while attempt count remains unchanged. It is not
the whole story: nominally similar phases have different retry totals, and the
sender carries outstanding data and RTT state between bursts.

Backup is the dominant competing flow. In truth 3 it sends 2,299 attempts in
20–24 s against Dropbox-2's 210; 2,089 are offered at its peer, a 210-attempt
shortfall. Combined endpoint shortfalls are 257 versus 271 port refusals in
that nominal window. The difference remains unattributed because scopes and
cutoffs differ. In 16–20 s, Dropbox-2 is silent while Backup sends 4,050 and
S12→S13 still refuses 169 packets. This rules out attributing every drop window
to Dropbox-2 itself.

Other Dropbox senders on S11 also have exactly repeated active-window totals
(525 and 657) while their old-sequence fractions vary around 8–12% on the known
leaky link. Fixed attempt volume despite retries is therefore not unique to
Dropbox-2 in these captures (`../customer-sweep/loss-response-windows.csv`).

## Measurement limits and what would distinguish a new egg

All original logs decode completely: **64,509 / 50,490 / 47,295 bytes**. The
run3 host counters and sequence counters are independent of successful pair
inventory installation; S12's substantial untracked-pair count cannot be used
to subtract packets from these direct port totals. Identical duplicate final
snapshots are deduplicated, not added. No conflicting selected snapshots were
found; S12/S13 final status reports show zero flags and zero skipped collector
samples. Complete decode still does not guarantee complete pair coverage.

The uploaded logger's sequence code was inspected at `bc1c79a`, not inferred
only from the current checkout. Source/decoder/input hashes are in `summary.json`.
There is no raw hidden-server packet trace, source RTT/RTO log, or delivered
sequence set here. Multiple streams, sequence reset and individual spurious
retry causes cannot be conclusively separated by this telemetry.

A discriminating follow-up would record a bounded per-source sequence history,
ACK sequence/timing, maximum-sequence progression and offered packet counts at
100 ms granularity through several active bursts. At the peer, count first
versus duplicate sequence deliveries; at the shared egress, preserve timing
and total refusals. That would separate genuine retransmissions from stream
mixing and show whether new-data progress collapses during RTT increases.
Compare against ordinary fixed and AIMD senders on the same breathing link;
requiring only “constant attempts plus repeats plus drops” has demonstrated
ordinary matches. No new claim was submitted or detector changed in this audit.

## Reproduce

```sh
python3 runs/submit/run3/dropbox2-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
python3 runs/submit/run3/dropbox2-analysis/check-controls.py
```

Outputs: `run3-windows.csv`, `run3-repeat-seconds.csv`, `raw-endpoints.json`,
`older-traffic.csv`, `older-routes.csv`, `older-pairs.csv`, `link-seconds.csv`,
`summary.json`, `flow-controls.csv`, `CONTROL_CHECK.json`.

Source semantics: `src/flow.rs` (`tick`, `detect_losses`, `rto`, `on_ack`,
`law_on_loss`); `src/app.rs` (`deliver`); historical
`bc1c79a:examples/our_logger/src/run3_discovery.rs` (`sequence`, `mirror`,
`egress_stage`) and `run3.rs` (snapshot emission).
Prior evidence: `../drop-analysis/FINDINGS.md`, `../../run2/readable.txt`,
`../../claim-egg28/RESULT.txt` (Egg 15 server outcome).
