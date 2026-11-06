# Amazon bot investigation: truth runs 1 and 2

Analyzed November 5, 2026. User-supplied premise: **Amazon bot is an egg**.

**Strongest candidate: `10.29.156.200`, labeled Amazon (Prime member).**
It is a single source sending continuous, small TCP packets to a dedicated
destination, while the surrounding shoppers send larger packets in on/off
cycles. Run2 establishes this directly; run1 strongly corroborates the same
behavior through the observed pair and anonymous counters. Subsequent claim 16
won **Egg 12 · Traffic · Amazon shopping bot**, confirmed by the user-supplied
Canvas screenshot at 10:56pm on Nov 5, 2026 (92 -> 108 points, hard). See
[the reply](../../claim-amazon-bot/RESULT.txt). The win confirms the submitted
detector, not every packet-level inference or threshold in this investigation.

The two shoppers' aggregate patterns are consistent with the supplied ordinary
Amazon preset. The logs cannot rule out an additional bot hidden inside either
aggregate: they retain first-seen pairs, not per-source packet histories.

## Inputs, coverage, and accounting

- `runs/submit/run1/team.log`: **64,509 / 64,509 bytes decoded**.
- `runs/submit/run2/team.log`: **50,490 / 50,490 bytes decoded**.
- Both customer files were inspected; their six Amazon mappings agree.
- Run1's actual binary dictionary contains only 15 ranges, **none Amazon**.
  Amazon data is included in customer zero together with unrelated traffic.
  Supplying a richer `customers.txt` cannot recover missing counter identity.
- Run2 starts with 30 ranges and extends to 82. Its Amazon source IDs are
  17, 18, 22; peer endpoint IDs are 49, 59, 48, respectively.
- Measurement seconds are **0–38**, covering approximately the first 39 seconds
  of a 40-second run. Do not extrapolate a final unmeasured second.
- S7 and S8 have every traffic second in both runs. S12 is missing second 3 in
  run1; all S12 traffic seconds are present in run2.
- Run1 counters are absolute per-window observations with older sender-oriented
  attribution. Run2 counts actual local senders and receivers, with held-value
  compression: a cell is refreshed after a sufficiently large change and at
  ten-second boundaries. Reconstructed totals and flat intervals are estimates.
- Receive counters measure packets offered to host egress, not confirmed host
  delivery. ACK observations provide additional evidence, but small differences
  between reconstructed totals do not establish loss or retransmissions.

`summary.json` records input hashes, dictionary IDs, decoding coverage, source
sets and intersections. `traffic-explicit.csv` preserves the actual reported
cells, including zero stops. `traffic-held.csv` distinguishes explicit cells
from carried values. The native Rust printer independently agrees with the
Python extraction's run2 Amazon TCP and ACK totals.

## All six ranges and observed connections

| Supplied range | Role / actual observed endpoint | Switch | Observed non-self connection |
|---|---|---|---|
| `10.29.156.0/24` | Shoppers A; **exclude `.200` by longest-prefix match** | S7 | Many sources → `10.36.149.85` |
| `10.29.156.200/32` | Prime member | S7 | `.200` → `10.11.144.70` |
| `10.34.207.0/24` | Shoppers B, including an ordinary observed `.200` source | S7 | Many sources → `10.27.6.3` |
| `10.36.149.0/24` | Shoppers A peer; observed `.85` | S12 | Receives shoppers A; sends ACKs |
| `10.11.144.0/24` | Prime peer; observed `.70` | S8 | Receives Prime; sends ACKs |
| `10.27.6.0/24` | Shoppers B peer; observed `.3` | S12 | Receives shoppers B; numbered ACK identity collides |

All recorded Amazon non-self PAIRS fit these three paths in both runs. There
are **no recorded outside destinations, cross-shopper destinations, shopper
sources contacting the Prime peer, or Prime packets contacting the shoppers'
peers**. This is an absence in bounded observations, not proof no other packet
ever existed. The named destination `/24`s each expose one address here; these
logs do not establish that their other 255 addresses are unused.

Run1 has 83 Amazon non-self pair rows plus six self-announcements; run2 has 98
plus six. The self-pairs are startup announcements, not scanning or loopback
application exchanges. Peer announcements establish `.85` at S12, `.70` at S8,
and `.3` at S12 in both logs.

| Source population → destination | Run1 observed sources | Run2 observed sources | Shared | Union |
|---|---:|---:|---:|---:|
| Shoppers A → `10.36.149.85` | 45 | 52 | 32 | 65 |
| Prime → `10.11.144.70` | 1 | 1 | 1 | 1 |
| Shoppers B → `10.27.6.3` | 37 | 45 | 27 | 55 |

The full address inventory and first report second are in `pairs.csv`.
Shoppers A pairs appear in report seconds 0–1; B in 4–5; Prime in 0.
PAIRS is a first-seen source/destination hash mechanism, subject to hash
collisions, controller event limits, and report loss. It is not a packet
sample weighted by frequency. A source appearing once could send once or
thousands of times. Later absence does not mean a source stopped.

The changed source sets therefore do **not** establish host churn between runs.
In run2, source-side new-pair hash counters record 101 for A, 67 for B, and 2
for Prime. Prime's two match its announcement and single destination. For A/B,
the counts are consistent with more sources than PAIRS retained, but they are
not exact host counts or TCP-connection counts. No ongoing Prime new-pair
activity is recorded after startup.

## Run2: volume, direction, sizes, and timing

All totals below cover seconds 0–38 and include the first TCP packet classified
as unnumbered. **These are held-counter estimates.** Bytes are decimal.

| Source | TCP sent | TCP bytes | TCP offered at paired receiver | ACKs received at source | Nominal active rate |
|---|---:|---:|---:|---:|---|
| Shoppers A | 3,660 | 3,660,000 | 3,660 | 3,673 | about 159–160 packets/s, 1.27 Mbit/s |
| Prime | 1,833 | 366,600 | 1,833 | 1,833 | about 47 packets/s, 75 kbit/s |
| Shoppers B | 2,285 | 2,285,000 | 2,285 | 2,294 | about 120–121 packets/s, 0.96 Mbit/s |

- **Prime:** 200 bytes per TCP packet in every explicit data cell. Active in
  every measured second, including both groups' shared idle periods around
  seconds 12–14 and 28–30. The reconstructed sending rate is 47 packets/s in
  every second when the first packet is included. There is no late onset,
  shutdown, destination expansion, or visible return application-data stream.
- **A:** 1,000-byte TCP packets. Main active intervals are approximately
  `[0,8)`, `[16,24)`, and `[32,39)` (capture ends before the next stop).
  Explicit zeros at seconds 8/9 and 24/25 verify the off intervals. One packet
  is assigned to second 15 and one to 31 near restart boundaries.
- **B:** 1,000-byte TCP packets. Main active intervals are approximately
  `[4,12)`, `[20,28)`, and `[36,39)`. Explicit zeros at 12/13 and 28/29 verify
  the stops. Its initial packet is recorded in second 3; isolated restart
  packets appear in seconds 19 and 35. The main cycle is offset four seconds
  from A, with approximately eight seconds on and eight off.
- The supplied `worlds/practice/practice.toml` already gives ordinary Amazon
  shoppers an **8 s on / 8 s off** pattern. `src/world.rs::flow_for` implements
  Amazon demand as `Demand::OnOff`. Periodicity by itself is not a useful bot
  discriminator.
- Every identified Amazon endpoint has **zero recorded UDP**, zero non-startup
  other-protocol traffic, and no identified peer-to-shopper TCP response data.
  The reverse traffic is 40-byte ACKs. Thus there is no logged HTTP response
  size, URL, payload, TCP port, or user-agent evidence for scraping/purchasing.

The sparse size sampler independently corroborates the split: all eight Prime
windows report four samples and all quartiles code 123 (about 197 bytes), while
the sampled shopper windows report code 160 (about 981 bytes). These logarithmic
codes are compatible with the exact 200/1,000-byte counter ratios. Four samples
per window cannot exclude rare other packet sizes.

Each source has only **one unnumbered TCP packet**, at its initial start, with
the same size as its normal stream. This is not evidence of a second hidden
traffic stream: the simulator starts sequence numbers at zero, and the TinyVM
sequence field returns zero for both sequence zero and an absent sequence.

![Amazon traffic across the two runs](amazon-traffic.png)

## Run1 corroboration and its limits

The exact pair `10.29.156.200 → 10.11.144.70` and both endpoint announcements
appear in run1 as well as run2. Run1's anonymous S8 receive TCP counter contains
**1,463 packets / 292,600 bytes**, exactly 200 bytes per packet in every second,
at 37–38 packets/s continuously. Its anonymous numbered ACK-send counter has
1,462 packets; one unnumbered startup ACK brings that to 1,463.

Together with the pair, S8 attachment, run2 direct identity, and matching packet
size, this strongly associates the anonymous S8 stream with Prime. The counter
itself does not carry Prime's address, so the association remains an inference.
The run2/run1 receive-volume ratio is **1.253**. That is consistent with roughly
25% more offered traffic, not a bot turning on only in run2. It does not prove
the server's exact load parameter.

There is an independent, conditional check at S7. For each second's anonymous
numbered TCP packets `P` and bytes `B`, a two-size mixture of 200 and 1,000 bytes
would have `N200 = (1000*P - B)/800`. All 39 seconds produce nonnegative integer
values, totaling **1,462 200-byte numbered packets**. This agrees with the
receiver's numbered ACK count. It depends on the two-size assumption and is
not a replacement for source attribution. `run1-mixture.csv` preserves it.

The residual 1,000-byte traffic combines shoppers with Steam and possibly other
anonymous senders. Its repeated 16-second phases support periodic traffic but
do not uniquely decompose A/B volumes or rates. **Do not claim exact run1
per-shopper totals from this aggregate.** The local `worlds/truth-like/run1.toml`
is a manually reconstructed test world, not the hidden input; its Amazon rate
and duty-cycle settings cannot resolve this ambiguity.

## Routes, congestion, TTL, and false anomalies

Run2 routes for all three sources are unchanged across every recorded refresh:

- A/B data: **S7 p3 → S12 p0 → local host**; ACKs return over S12 p0 → S7 p3.
- Prime data: **S7 p2 → S8 p1 → local host**; ACKs return over S8 p1 → S7 p2.
- Prime's source and destination resolve to host port 100 in route records;
  A's peer resolves to host port 100 at S12. Host routes beyond port 101 collapse
  to the logger's `p102` overflow representation, so do not read B's printed
  `p102` as its physical host port.

Each interswitch link has a recorded capacity of **10 Mbit/s**. No customer
egress drops are recorded at S7 or S8, or on S12 p0. S12's recorded drops are
on **p2 toward S13**, outside the observed Amazon paths. These do not establish
Amazon loss. No new route, reroute, or recorded Amazon low-TTL event appears.
The low-TTL sampler is bounded; absence does not establish every Amazon TTL.

The forward S7→S12 link reaches 10 Mbit/s around seconds 12–15 and 28–31.
In run2, Steam's own source counter rises to about 1,243–1,250 packets/s in
those intervals while the shoppers are mostly off. Its load explains this
plateau. Keepalive p99 for S7→S12 peaks at 3.79 ms in run1 and 3.04 ms in run2;
S7→S8 remains about 0.55 ms. These are link observations, not individual
Amazon RTT measurements. They do not identify a flood by Prime or shoppers.

**Shoppers B's missing peer ACK identity is a table collision.** Run2 labels
only the initial unnumbered ACK under `10.27.6.3`, even though B receives 2,294
ACKs. Reconstructing S12's seven host ports from announcement order, as the
supplied simulator assigns them, puts `.3` on port 104 and Steam peer
`10.40.113.187` on port 105. Under the archived logger hash:

`bucket = (16*IPv4 + class_code + 1 + port_field) & 124`

the target's numbered ACK lookup lands in bucket **28**. All three usable
slots are already occupied in second 0 by resolved keys for:

1. `10.27.6.3`'s startup announcement;
2. `10.40.113.187`'s startup announcement;
3. `10.40.113.187`'s numbered ACKs.

Those keys persist, and B's main traffic starts later. This freshly reproduces
the bucket conclusion of `runs/submit/run2/FASTLY_MAP_AUDIT.md`; the port-order
assumption is explicit in `summary.json`. Its numbered ACKs are consequently
consistent with S12's unresolved ACK bucket, rather than a silent server.
That bucket contains 5,925 packets and also loses other peers' ACK identities,
so its entire count must not be assigned to Amazon.

A's 13 extra reconstructed ACKs and B's nine extra ACKs are small enough that
compression/boundary effects prevent a retransmission inference. Prime's exact
held-total match likewise is not a mathematical guarantee of zero packet loss.

## Follow-up: alternate destinations and unacknowledged side traffic

A fresh raw-log scan found zero unexpected Amazon non-self pairs among all
83 run1 and 98 run2 observations. Run2 source TCP-minus-returned-ACK counts
are 0 for Prime, -13 for A, and -9 for B over the captured interval. In each
reconstructed second, Prime's difference is zero; A/B range from -1 to +1.
These are aggregate held-counter comparisons, not packet/sequence matches.
There is no positive sustained deficit supporting an unacknowledged side stream.

The archived run2 source at commit `3994ac8` confirms an important distinction:
Amazon's three source ranges are in the startup longest-prefix table. Their
source lookups bypass the collision-prone fallback map. Consequently, packets
sent from these IPs to an unlisted destination still contribute to the named
Amazon source counters, even if the receiving endpoint loses its identity.
The anonymous S7 traffic bucket cannot simply be assigned to a hidden Prime
stream on the basis of a destination collision.

No Amazon source UDP is recorded, and each source's only unnumbered TCP is
its single initial packet. This is unlike a persistent unnumbered side stream.
An extra acknowledged same-size flow could still be merged into the aggregate;
rare events, same-mean size mixtures, missed PAIRS, packet timing, and payload
channels remain beyond these logs' resolution. Run1's anonymous Amazon counters
provide substantially weaker exclusion. Details: `SIDE-TRAFFIC-CHECK.json`.

## Candidate ranking and a discriminating next measurement

1. **Prime `.200`: strongest.** One source, separate peer/path, 200-byte TCP,
   continuous demand through shopper off periods, unchanged pair and matching
   small-packet behavior in both runs. This is compatible with a scripted
   polling/request bot. The logs cannot establish application intent, and an
   ordinary constant-rate client could reproduce it.
2. **A bot hidden inside A or B: unresolved.** Existing shopper totals merge
   all source IPs. A same-size bot using the ordinary peer can be invisible
   to both aggregate rates and first-seen PAIRS. The listed IPs cannot be
   ranked by volume, interval regularity, or persistence from these logs.
3. **Shopper bursting, peer ACK silence, or Amazon-driven link saturation:
   weak explanations.** The first matches the supplied preset; the second
   has a reproduced table collision; the third is accounted for by Steam.

A focused logger should retain, at host ingress, per-source packet/byte totals,
small size-bin counts, active-time bins, destination counts, and interarrival
summaries for both shopper `/24`s with the Prime `/32` treated separately. Pair
that with explicit receiver counters and an overflow count. Observe repeated
off intervals and compare Prime with individual shopper addresses. This would
distinguish a single persistent small sender from an aggregate containing a
minority bot, without depending on the current exact 47 packets/s rate.

Before spending a claim, candidate rules need controls for an ordinary steady
client, all-shoppers-steady traffic, a bot inside the `/24`, changed rates and
sizes, different destinations, phase shifts, and ACK-map collisions. The logs
support prioritizing Prime; they do not yet prove which predicate the hidden
egg scorer expects.

## Reproduce and inspect

```sh
python3 scripts/analyze-amazon.py
```

- `pairs.csv`: every recorded Amazon-related pair, with exact IPs and ranges.
- `traffic-explicit.csv`: raw Amazon counters and relevant unknown counters.
- `traffic-held.csv`, `totals.csv`: reconstructed traffic with semantics labels.
- `sizes.csv`: sampled size codes and decoded approximate quartiles.
- `run1-mixture.csv`: conditional decomposition with raw packet/byte inputs.
- `raw-context.json`: link, route, capacity, loss, size, and TTL context.
- `summary.json`: hashes, coverage, full source sets, and collision evidence.
- `amazon-traffic.png` / `.svg`: exportable comparison figure.

Source semantics checked in `examples/our_logger/src/{held,addressed,low_ttl,
size_quintiles}.rs`, `examples/our_logger/ADDRESS_FORMAT.md`, `src/app.rs`,
`src/packet.rs`, `src/flow.rs`, and `src/world.rs`. No raw captures, existing
findings, submitted binaries, or claim ledgers were changed by this analysis.
