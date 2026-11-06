# Amazon bot: constant host among intermittent shoppers

Build and validate: `make check-amazon-bot`.
**Current validation has three known failures:** the reconstructed 4-on/12-off
positive model has only 11 active shopper seconds. Its YES labels are retained,
and the check command exits nonzero. The requested 12/12 rule is implemented.
Winning claim artifacts: `runs/submit/claim-amazon-bot/`.
**Claim 16 won Egg 12 · Traffic · Amazon shopping bot** (Nov 5, 2026,
10:56pm America/Chicago). The user-supplied Canvas screenshot shows
92 -> 108/200 points: **hard, 16 points**. See
[the reply](../../runs/submit/claim-amazon-bot/RESULT.txt).
The archived WASMs match the supplied Downloads pair; the screenshot does
not display binary hashes. The original source snapshot is preserved.

The hypothesis is a single continuously sending TCP host inside the same /24
as an intermittent Amazon shopper population. The independent world author
received only the assignment, raw truth logs, public simulator/decoder source,
and the requirement "Amazon bot: constant traffic". It independently found
the steady Prime member inside the bursty shoppers' /24. It did not read this
detector, earlier Amazon findings, or other claim suites when labeling worlds.

The customer association matters: normal Login and Fastly traffic can also
be steady. A generic "constant small TCP" rule is insufficient. Instead this
rule requires a steady individual and a separate intermittent population in
the same /24. No exact IP, host suffix, customer ID, packet size, destination,
ACK fraction, or 47-packet/s equality is used. The fixed S7 observation point,
/24 relationship, and numerical thresholds below are explicit hypotheses.

## Detector requirements

Ignore the first measurement second. All subsequent seconds 1–38 must be
known for both profiles. Each profile represents one physical host port's
TCP source traffic; identity flags prevent a multi-host aggregate from being
mistaken for a single steady source.

| Requirement | Exact rule | Reason / limitation |
|---|---|---|
| Observation point | TCP Data at S7 host ingress, physical ports 100–131 | Both Amazon groups and Prime attach at S7 in truth. The claim network is fixed; moving the customer elsewhere is unsupported. |
| One individual sender | Candidate port has exactly one observed TCP source IP over the capture | Rejects constant aggregates made from multiple intermittent hosts. Another TCP source sharing that port causes rejection. |
| Sustained rate | Median of 38 post-startup packet counts >=10 packets/s | A chosen floor to exclude tiny background activity, not a published grader threshold. |
| Constant over time | At least 36 consecutive counts among seconds 1–38 >0 and within `floor(median/20)` of the median | At median 47, accepted counts are 45–49 inclusive. The qualifying window is seconds 1–36, 2–37, or 3–38. Every second inside it must pass; all 38 must still be measured. |
| Same customer block | A different host-port profile shares the candidate's top 24 source-IP bits | Preserves the observed Prime-inside-shoppers relationship under address changes. Assumes this relationship survives claim reshuffling. |
| Intermittent shopper population | >=12 zero-count seconds and >=12 seconds with >=5 TCP packets | No exact shopper rate, packet size, 8/8 schedule, or phase match. |
| Repeated activity | At least one >=4-second zero run has an active (>=5) second before it and after it | A simple late start or permanent stop cannot establish the shopper pattern. |
| Group integrity | Neither profile contains TCP sources from different /24s | No accidental association through an aggregated host port. Shopper profile may contain several IPs within its /24. |
| Valid measurement | Known relevant seconds; no invalid capture, bad format, conflicting duplicate, or >16 distinct profiles | Missing data is UNKNOWN, never silently zero. |

The shopper 12-active / 12-silent requirements are totals over seconds 1–38,
not consecutive 12-second runs. The separate four-second silent-run condition remains.

The rate tolerance is ±5% of the learned median (rounded down to whole packets),
with no two-packet minimum tolerance. Medians 10–19 have zero whole-packet
tolerance, so at least 36 consecutive counts must equal the median exactly.
At least 36 consecutive post-startup seconds must be active and inside this band.
Only seconds outside that uninterrupted window may be silent or outside the band.
The median is learned from all 38 post-startup counts. Unknown seconds reject.

There is deliberately **no packet-size condition and no ACK condition** in
this constant-traffic hypothesis. The 200-byte/1,000-byte distinction is useful
evidence, but has not been established as a necessary egg condition. Bytes are
retained for inspection and independent audit, not used to make the decision.

## Original truth evidence versus requirements

Both original logs fully decode: run1 64,509 bytes; run2 50,490 bytes. Run1
does not include Amazon in its 15-range counter dictionary. Run2's values use
held-counter reconstruction. These are evidence checks, **not execution of
the new detector on compatible truth logs**.

| Property | Run1 | Run2 | Current requirement |
|---|---|---|---|
| Source attachment | Prime→peer PAIRS observed at S7 | Source counters and routes at S7 | S7 only |
| Steady source identity | `10.29.156.200 → 10.11.144.70` pair; anonymous traffic counters | Separately counted `10.29.156.200/32` | Single TCP source on its physical port; literal address not matched |
| Continuous traffic | S8 anonymous 200-byte receive stream is 37–38 packets/s in every second; Prime association inferred | Prime sends 47 packets/s in each reconstructed second, including its first sequence-zero packet | At least 36 consecutive post-startup seconds active and near learned median |
| Median >=10 | Approximately 38 inferred | 47 | >=10 |
| Rate tolerance | Inferred 37–38 is within the rule | Held values 47 throughout are within the rule | ±floor(N/20) (±5%) |
| Intermittent same-/24 shoppers | Address map establishes association; shopper-specific timing cannot be isolated | Parent `10.29.156.0/24` has 22 active (>=5), 14 zero, and two one-packet boundary seconds after startup | >=12 active, >=12 zero, and resume after >=4 silent seconds |
| Distinct host attachments | Not individually recoverable from anonymous routes | Prime ACK route p100; shoppers use the overflow host-port route, so distinct attachments | Different physical ports |
| Sizes | Anonymous Prime-like stream 200 bytes/packet | Prime 200 bytes, shoppers 1,000 bytes | Informational only |
| ACKs | Anonymous S8 ACKs support the Prime association | 1,833 sent TCP / 1,833 received ACKs, held estimates | No ACK predicate |
| Exact capture format | Not available | Not available | New exact per-port source counts and identity flags |

The shopper schedule is nominally 8 seconds on / 8 seconds off (50% duty cycle).
In seconds 1–38, active intervals 1–7, 16–23, and 32–38 total 22 seconds;
zero intervals 8–14 and 24–30 total 14, with one-packet bins at 15 and 31.
The truncated observation window contains parts of three on periods and two
off periods. No exact active/silent ratio is required. The 12/12 threshold is conditional
on sufficient activity within the capture: it rejects the older reconstructed
4-on/12-off model, whose shoppers have only 11 active post-startup seconds.

The two one-packet shopper seconds may reflect sampling boundaries; their exact
count is not a detector requirement. Counts 1–4 qualify as neither active (>=5)
nor silent (0). The twelve-silent-second and four-consecutive-silent-second
checks still require exact zero; they do not treat a one-packet bin as silent.

The supplied name "Prime member" is not assumed to mean the egg is confirmed.
The handout does not publish the Amazon bot's exact near misses. This is a
testable hypothesis, not a recovered hidden specification.

## Focused logger and format

The broad logger is unchanged. This standalone crate reuses the SDK and the
existing local-counter approach, reducing capture to S7 host-ingress TCP.
No packet punts, network reports, routing decisions, or forwarding changes
are required. All other switches install empty observation programs.

The data plane retains one first-source key per physical host port, packet
and byte totals, and sticky flags for another source or another /24 on that
port. There is no hash table, collision-based identity loss, or literal port
identity assumption. Packet counts are exact cumulative TinyVM counters.
The controller takes one-second differences; it does not use the truth
logger's held-value compression. ACKs and zero-byte startup announcements
are excluded by the TCP Data/host-ingress classification.

At the final timer (about second 39), the logger writes profiles for every
active TCP port, including negative profiles. Before a port first sends,
complete snapshots establish zero counts. Skipped intervals remain UNKNOWN;
the first counter difference spanning a gap is also UNKNOWN. Missing arrays,
decreasing packet counters, changed source keys, packet count overflow, and
nonmonotonic timer timestamps invalidate capture. If the final callback never
arrives, the log remains empty and the detector returns false.

Each little-endian profile is **180 bytes**:

```text
magic=0xa6:u8, version=1:u8, kind=1:u8, port_index:u8,
first_source_ip:u32, multiple_sources:u32, mixed_network:u32,
total_tcp_bytes:u64, packet_counts:[u32;39]
```

`u32::MAX` marks an unknown count. Flag fields are 0 or 1. Kind 2 rejects
the entire capture. Exact duplicates and reordered profiles are accepted;
conflicting duplicates, invalid flags, unknown format/version, and truncated
records reject. Up to **16 active TCP ports** are supported; more emits an
invalid record. Traffic on host ports >=132 also invalidates capture.

Maximum valid log: **16 × 180 = 2,880 bytes**; invalid record: 180 bytes.
This also fits the per-call 4,096-byte returned-action ceiling. The single
TinyVM stage uses five 32-slot counter arrays, one overflow counter, and one
32-slot register array. Actual 16-profile, 17-profile, and out-of-range-port
simulations verify the action/capture behavior.

## Independent worlds and results

All world conditions are listed in [the independent world README](../../worlds/amazon-bot/README.md)
and [the fixed-S7 case table](../../worlds/amazon-bot/s7/README.md).
Generate deterministically with `python3 scripts/make-amazon-worlds.py`.

The original 22 worlds randomize source placement as a portability challenge.
They are preserved unchanged and are **not claimed to pass this S7-only
logger**. A separate matched S7 suite moves the Amazon source groups and
candidate source apps to their observed switch, preserving IPs, rates, peers,
and independent yes/no labels. The test runner uses these explicit variants.
The public world format cannot represent overlapping /24 and /32 app prefixes;
disjoint /26 shoppers and /30 candidates inside a shared /24 preserve the
association. The READMEs document that modeling limit.

| Validation | Result | What it checks |
|---|---|---|
| 7 YES worlds × 3 loads | 21/21 | Reference, shuffled addresses/app order, slower/faster, shifted shoppers, second Amazon group, two bots |
| 3 OFF worlds × 3 loads | 9/9 | Ordinary traffic only, receive-only candidate, more ordinary shoppers |
| 6 near misses × 3 loads | 18/18 | Small bursty client, anti-phase client, wrong /24, two alternating hosts, staggered multi-host population, 12-second pause |
| Fuller reconstructed traffic model × 3 loads | 0/3 — regression | The model uses 4 s on / 12 s off shoppers, yielding 11 active seconds after startup; the new >=12 active requirement rejects all loads despite the steady candidate |
| Grid-mapped practice truth worlds × 3 loads | 9/9 | Installation/runtime checks and negatives; these have no captured S7 TCP sources |
| Capacity checks | 3/3 | 16 profiles accepted, 17 rejected, out-of-range host port rejected |
| Actual detector WASM integrity/boundary cases | 48/48 | Threshold edges, unknowns, duplication, order, truncation, invalid format, association, capture limits |
| Independent full packet-trace audits | 4/4 | All 546 emitted port-seconds, identities, flags, and byte totals match exact ingress events |
| Native switch/detector unit tests | 6/6 | Capture gaps/resets, rule boundaries, parsing |
| Native detector-only unit tests | 4/4 | Detector without switch feature |

**60/63 labeled simulation outcomes**, plus **18 unscored exploratory outcomes**.
Loads are 1.0, 1.25, and 1.5. Typical reference log: 540 bytes; fullest
reconstructed model: 1,260 bytes; capacity maximum: 2,880 bytes.
`runs/amazon-bot-validation/RESULTS.json` records each outcome. A copy of the
validation report is archived with the prepared WASMs.

The independent author also validated all 44 original/fixed-placement worlds
without this logger and inspected full packet traces for individual-versus-
aggregate continuity. That separate evidence is retained in the world folder.

## Explicit exploratory behavior and remaining limits

These cases have no independent boolean ground truth; they are not counted
as passes:

| Exploratory world | Detector result | Interpretation |
|---|---|---|
| Continuous UDP | false at all three loads | This build targets TCP only |
| Continuous 1,000-byte TCP | false at all three loads | Load 1 is below the rate floor. At 1.25 and 1.5, medians 12 and 14 give zero whole-packet tolerance; 9 and 3 seconds respectively differ by one packet, preventing a 36-second qualifying window. No packet-size predicate is used. |
| Starts at second 15 | false | Too few of the 38 post-startup seconds are active (36 required) |
| A shopper itself adds a constant side flow | false | Multi-source port and/or changing aggregate cannot establish this separate single-host hypothesis |
| 900 ms on / 100 ms off | true | One-second bins cannot establish gap-free subsecond sending |
| Entire Amazon population steady | false | No separate intermittent shopper population remains |

The detector would also accept a non-Amazon workload with the same observable
relationship. It cannot read customer names, application intent, payloads, or
hidden egg IDs. Requiring an intermittent sibling may miss a bot if its peers
are absent or all steady in a claim run. Requiring a separate single-source
host port may miss a bot sharing a port with other TCP sources. Exact /24
association and fixed S7 placement are deliberate scope choices, not universal
bot identification. The server confirmed Egg 12 for claim 16; that win does not establish every
threshold as necessary or prove these choices identify all possible bots.
The local synthetic-model failures remain recorded separately.
