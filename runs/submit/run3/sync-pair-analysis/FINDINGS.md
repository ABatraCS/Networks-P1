# Two Sync senders: common schedule, different rates

Investigated November 8, 2026. **The two Syncs behave alike in the available
history, apart from rate and the resulting packet placement within bins.**
There is no measured asymmetric loss, replay, request/reply role, or extra
application stream between them. The common late start remains an unresolved
feature; matching an ordinary model does not prove there is no hidden egg.

This follows the all-customer comparison and adds all **1,600 fine counter
cells**, both directions and all four packet classes, exact ACK timing by bin,
explicit final repeat counters, endpoint snapshots and shared-link events.
All three original logs decode fully: 64,509 / 50,490 / 47,295 bytes.

## Identities: also clearing up the Dropbox names

There are **three distinct Dropbox senders**, not two:

| Name | Source attachment | Peer attachment | Behavior |
|---|---|---|---|
| Dropbox | S11 p100, `10.30.171.86` | S12 p101, `10.1.81.222` | 525 attempts per active truth-3 4 s window |
| Dropbox | S11 p102, `10.6.79.218` | S12 p102, `10.62.20.229` | 657 attempts per active window; aligned with the first |
| Dropbox-2 | S12 p106, `10.5.178.51` | S13 p102, `10.47.124.40` | 210 attempts per active window; bursts about 2 s later |

The first two cross the leaky S11–S12 link; Dropbox-2 crosses the breathing
S12–S13 link. Its name is not a shorthand for the second S11 source. Distinct
attachment, address, destination, timing and network symptoms establish it as
a separate source. Its behavior still does not by itself establish a new egg.
The Dropbox-2 peer association comes from older pairs; truth3's pair export
omits it. See [Dropbox comparison](../dropbox-analysis/FINDINGS.md) and
[Dropbox-2 analysis](../dropbox2-analysis/FINDINGS.md).

The Sync sources are:

| Property | Sync on S1 p101 | Sync on S1 p102 |
|---|---|---|
| Source IP | `10.45.163.30` | `10.23.92.42` |
| Peer from truth2 pairs | `10.53.116.114`, S6 p102 | `10.42.31.77`, S6 p100 |
| Source identity first mapped in truth3 | 0.102001984 s | 0.102001984 s |
| First positive data bin | nominal [19.9,20.0) s | same |
| Complete bursts recorded at fine resolution | [19.9,21.0), [23.9,25.0) | same |
| Attempts per complete burst | 64 | 70 |
| ACKs returned for each complete burst | 64 | 70 |
| Explicit equal/below-highest totals at ~39 s | **0 / 0** | **0 / 0** |
| Positive-size source-ingress traffic during [18,28) | TCP data only | TCP data only |
| Positive-size traffic returned to source during [18,28) | ACKs only | ACKs only |

Run3 independently learns the source and peer attachments but does not log
these Sync source/peer pairs. Pair association uses truth2 and the matching
volumes, with that limitation retained. These are port histories: one learned
IP per source port supports attribution but cannot prove exclusive ownership.

## The exact first-burst comparison

Counts are exact: their codec values have equal lower and upper bounds.
The second complete burst repeats **each of these counts exactly**, shifted
by 4 seconds. There are also 29 intervening recorded zero bins.

| Nominal bin | p101 data | p101 returning ACKs | p102 data | p102 returning ACKs |
|---|---:|---:|---:|---:|
| 19.9–20.0 | 1 | 0 | 1 | 0 |
| 20.0–20.1 | 6 | 7 | 6 | 7 |
| 20.1–20.2 | 6 | 6 | 7 | 7 |
| 20.2–20.3 | 7 | 6 | 7 | 7 |
| 20.3–20.4 | 6 | 7 | 7 | 7 |
| 20.4–20.5 | 6 | 6 | 7 | 7 |
| 20.5–20.6 | 7 | 7 | 7 | 7 |
| 20.6–20.7 | 6 | 6 | 7 | 7 |
| 20.7–20.8 | 7 | 6 | 7 | 7 |
| 20.8–20.9 | 6 | 7 | 7 | 7 |
| 20.9–21.0 | 6 | 6 | 7 | 7 |
| **Total** | **64** | **64** | **70** | **70** |

The source's cumulative Data-minus-ACK count at **every sampled boundary**
is either zero or one for both senders. That does not bound the instantaneous
in-flight population between samples, but it shows no accumulating backlog at
this resolution. An ACK count exceeding a bin's data count is simply ACKs for
the previous bin crossing the measurement boundary.

The final partial burst begins at 27.9 s with one packet from each source;
their ACKs are outside the fine capture. Consequently [18,28) totals are
129 data / 128 ACKs and 141 / 140, not evidence of one lost packet per sender.

At ~36.002 s, the source / peer-offered / peer-ACK / returned-ACK counts are
**257 / 256 / 256 / 256** and **281 / 280 / 280 / 280**. These also capture
one new packet at the start of the next burst. For every 4 s snapshot after
20 s the pattern is the same: the peers have received all completed bursts,
while each source has emitted one packet of its next burst. No growing
endpoint discrepancy appears. This is not a packet-ID delivery ledger.

## What does and does not explain the shared late start

Both source identities are already observed around 0.102 s. Their cumulative
positive-byte totals remain zero through the 16 s snapshot; the 20 s snapshot
contains only the first 1,000-byte data packet, also captured in fine bin 199.
Thus their initial silence is present **before the inter-switch queue**, not
merely an absence at the receiver. Ping and Offsite at S1 continue generating
traffic during that initial interval, so S1 is not globally unable to observe
or receive its hosts' traffic.

Neither source receives positive-byte application traffic before its first
send in the cumulative records. In the fine window it receives only ACKs.
There is no observed network message from the other Sync or its peer that
triggers the common start. An external clock or unobserved signal is not ruled
out; the log does not expose application control logic.

There is a notable network timing relationship: S1–S6 has SILENT/HEARD events
ending with S1 hearing S6 again at **19.602 s**, and S6 hearing S1 at **19.502 s**.
The previous recorded recoveries are around 7.5–7.6, 11.5–11.6 and 15.6 s.
The first Sync data falls around 20 s, shortly after the last recovery. This
is compatible with a deliberate schedule avoiding the earlier flaps, or a
shared trigger; it is not evidence establishing either one. The customer
schedule then continues every 4 s after the last recorded flap. SILENT/HEARD
are keepalive-observation events, not exact physical outage transition times.

S1's drop reporting covers all seconds 0–38 and has **zero queue refusals**.
S6 also covers 0–38; its nonzero refusals are on p2 toward S7, the camera link,
not the Sync return direction or either peer host port. No nonzero Sync
sequence-repeat observations occur; both final records explicitly report zero.
Seq 0 is omitted by this counter, and actual sequence values are not exported,
so this does not prove every packet or transport connection was unique.

## The 19.9 s label is not a precise start time

The logger differences cumulative counters at ticks and labels each result
`tick - 1` (see `fine_series.rs`, `Channel::observe`). Snapshot callbacks occur
about 2 ms after the nominal boundary; S1 reports an overall offset range of
0–2.018880 ms. A packet arriving at **20.0013 s** can therefore appear in the
bin labeled [19.9,20.0). Both senders sharing that bin proves alignment only
to roughly 100 ms, not simultaneous packet emission or a particular leader.
It also means eleven occupied bins do not prove an application demand duration
of 1.1 s: a one-second demand can straddle eleven measurement bins.

## An ordinary independent schedule fits all recorded cells

`audit.py` constructs two independent paced streams:

- Start at 20 s; demand on for 1 s and off for 3 s.
- Rates **63.75 and 69.375 packets/s**, with 1,000 B data.
- Constant 1.3 ms from application emission to source observation.
- Constant additional 3 ms to the returning ACK observation.
- Sample at nominal boundaries + 2.001984 ms.

This matches **all 1,600 actual fine cells exactly**: 2 ports × 2 directions ×
4 classes × 100 bins. It includes the different source/ACK bin shapes and all
zero cells, with no communication between the two modeled senders, no loss,
no retry, and no changing rate needed.

**This is a fitted explanatory schedule, not a full network simulation, an
independent prediction, measured RTT, or recovered hidden configuration.** The
rates and delays were chosen to explain the observed bins. In particular,
ignoring the source-arrival delay causes bin mismatches; including it shows
that those mismatches do not require an unusual sender. A common model fitting
both establishes that no qualitative sender difference is needed to explain
the telemetry. It does not prove the server regards this behavior as ordinary.

## Cross-run checks and the failed claim

Truth1 directly names only the `10.23.92` source in the relevant dictionary:
its five complete bursts contain **47 packets** each. The other source is not
individually recoverable here. Truth2 names both: **54 and 58 packets** per
burst at the same coarse start bins 19/23/27/31/35. Truth3 gives **64 and 70**
in its two complete fine bursts. These are compatible with rate scaling and
quantization; the records do not establish the exact requested run loads.

In the old logs, the first burst's leading packet is in the sequence-zero TCP
class; the later leading packets are in numbered TCP class. There is no evidence
here that every burst starts by resetting its sequence to zero. Packet fields
do not expose a full TCP connection lifecycle, so this is not proof of a
single uninterrupted connection.

Claim 23's late-start detector returned no new egg. It tested an individual
source's initial silence and periodic bursts, not a required relationship
between two senders. Its failure does not resolve whether paired synchrony or
some finer unmeasured behavior is an egg. Nevertheless, paired synchrony alone
also matches the independent common-clock model above. Before another claim,
a useful distinction would have to go beyond the already-explained timing,
rate difference and clean ACK response. Exact first-packet timing, response to
a shifted start/recovery, or cross-flow reaction would be more discriminating;
the current hidden logs cannot provide that counterfactual.

## Reproduce and provenance

```sh
python3 runs/submit/run3/sync-pair-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
```

Outputs: `fine-all-classes.csv`, `data-and-acks.csv`, `endpoint-cutoffs.csv`,
`link-events.csv`, `link-latency.csv`, `older-traffic.csv`, `summary.json`.
The summary preserves log/decoder/script hashes, mappings, ACKs, explicit final
repeat records, drop coverage, nonzero drop inventory and logger health flags.
S1 and S6 report zero flags and zero skipped collector samples. No claim was
submitted or detector changed.
