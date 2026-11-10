# Akamai: a heavily preferred server plus a rotating tail

Investigated November 8, 2026. **Truth 3 supports a real destination hotspot,
roughly 70% toward `10.41.47.224`. It does not establish a broken load balancer
or a hidden egg.** Truths 1 and 2 do not contradict the hotspot: their 33–35
servers are inventories of distinct addresses, not measurements of traffic share.

All three original logs decode completely: 64,509 / 50,490 / 47,295 bytes.
The reproducible audit, input hashes, counter tables, and control results are
in [audit.py](audit.py) and [summary.json](summary.json). No claim was submitted.

| Observation | Truth 1 | Truth 2 | Truth 3 |
|---|---|---|---|
| Clients observed at S2 | 8 | 8 | 8, all on port 102 |
| Akamai destinations | 33 in first-pair inventory, through second 38 | 35 in first-pair inventory, through second 38 | 36 learned addresses in the 32.002006208 s destination snapshot |
| Distinct client/server pairs recorded at S2 | 51 | 59 | Only 1 Akamai request pair survives the limited pair export; cannot compare its fanout directly |
| Direct observations of requests to `.224` from different clients | 6 clients | 5 clients | 1 exported pair; destination volume is counted independently |
| Request packet share toward `.224` | Not recoverable from pair inventory | Not recoverable from pair inventory | 139 counted / 201 inferred request packets = **69.15%**, subject to source attribution below |
| Evidence of a newly appearing hotspot in truth 3 | None: `.224` already receives requests | None: `.224` already receives requests | Improved volume instrumentation reveals its magnitude |

## What the 139 / 201 calculation actually says

At the same S2 cutoff, the Akamai-user host port has **202 observations and
60,099 bytes**. This is consistent with its zero-byte startup announcement
plus **201 requests of 299 bytes**. Each later four-second interval contributes
25 requests; the first contributes 26. This is 6.25 requests/s, not a flood.

The destination counters for the server range contain:

| Destination group | Addresses | Counted packets | Counted bytes |
|---|---:|---:|---:|
| `10.41.47.224` | 1 | 139 | 41,561 |
| Other addresses with one counted packet | 25 | 25 | 7,475 |
| Other learned addresses with zero counted packets | 10 | 0 | 0 |
| Total | 36 | 164 | 49,036 |

The 37-packet difference from 201 is **unattributed volume, not packet loss**.
The logger learns addresses after observing traffic; counters start only when
the matching table entry is installed. A server's first request therefore
normally falls into the unknown-destination counter. Zero here means no packet
counted *after learning*, not that nobody contacted the server.

This explains why using 139 / 164 = 84.76% would overstate concentration.
New destinations lose a much larger fraction of their traffic to initial
learning than the repeatedly used destination does. Use the complete host
total as the denominator.

Accounting for one initially uncounted request per address leaves only one
additional unassigned request: **140 to the hot server and 61 elsewhere is a
plausible reconstruction**, not a recovered packet trace. It is compatible
with an approximately 70/30 split. One cumulative destination snapshot cannot
show whether that split held in every four-second interval.

**Attribution limit:** destination counters count eligible host ingress from
*all* local ports at S2, whereas 201 comes specifically from port 102. The
observed customer mapping, 299-byte mean for every counted Akamai destination,
and old client/server pairs support associating these requests with Akamai
users. But the log does not contain a complete `(source port, destination)`
volume table. Strictly, 69.15% is a lower bound on the user-port share **if
these destination counts all belong to that user traffic**. Foreign traffic
to the same server cannot be excluded solely by the incomplete pair inventory.

## It is not explained by losses or the ACK address

At all nine approximately 4, 8, …, 36 s cutoffs, S2 p102 source-ingress
packets/bytes exactly equal S7 p103 offered-to-host packets/bytes. Reverse
S7-source / S2-host-offer totals also match at all nine cutoffs. Actual cutoff
skews are preserved in [run3-windows.csv](run3-windows.csv); these are aggregate
comparisons, not packet-by-packet delivery proofs.

At 36 s the decomposition is especially clear:

| Measurement | Count |
|---|---:|
| User request data, 67,574 / 299 | 226 |
| Requests offered to the Akamai host | 226, plus its separate announcement observation |
| ACKs emitted at the server / returned to users | 226 / 226 |
| Server-side non-ACK reply data, (54,240 − 226 × 40) / 200 | 226 |
| Recorded equal/below-highest sequence observations at either endpoint, through ~39 s | 0 / 0 |

The source-port destination choice is observed *before* downstream queue
losses, so downstream loss cannot itself create this source-side preference.
The [separate drop audit](../drop-analysis/FINDINGS.md) records no S2 or S7
queue refusals. There is no evidence here of a request retry storm or a server
failing to answer. This does not establish per-server response latency or
prove that every reply matched the request with the same sequence number.

There is an ACK-address trap in the public simulator:
[App::deliver](../../../../src/app.rs) sets `ack.ip_src = self.ip`, the app's
primary address, rather than the request's destination address. Thus replies
classified as ACK can all come from `.224` even when requests are balanced
across other server addresses. ACK source concentration cannot establish a
request hotspot. **The 139 counter is for destination `.224` at S2 host
ingress**, and S2 p102 emits zero ACKs in the recorded cumulative ACK total.

The old truth-2 display's apparent late ACK deficit is also unsuitable as
loss evidence: its carried-forward traffic cells are estimates between explicit
updates. Neither that display nor first-pair counts are exact packet ledgers.

## Controls with the exact submitted truth-3 logger

Two public-simulator worlds use the archived `run3/switch.wasm`, SHA256
`e648c775ba7326def4275064a82e2086e182c21ff3d7185b08bc2f9e80f6541c`.
They are mechanism controls, not reconstructions of hidden truth.

| At ~32.002 s | Balanced, 36 destinations | Ordinary fixed peer |
|---|---:|---:|
| Requests in independent simulator trace | 201 | 201 |
| Actual requests per destination | 21 servers × 6; 15 × 5 | 201 to one server |
| Logger's counted requests per destination | 21 × 5; 15 × 4 | 200 to one server |
| Requests missing from destination counters due to learning | 36 | 1 |
| ACK sources in trace | All 200 ACKs from `.224` | All 200 ACKs from `.224` |
| Destination counters checked against actual table installation/removal and packet ingress | 36/36 match, packets and bytes | 1/1 match, packets and bytes |

Both simulations complete 40 s with no packet drops, observation drops, or
team-log refusals in their traces. The control's 201st request is counted at
the source cutoff before its ACK returns; that explains the 200 ACK count.
No detector was built or scored. The balanced control shows that ordinary
round-robin traffic plus this logger does **not** produce a false 70% request
hotspot. The fixed-peer control shows that concentration by itself is ordinary
behavior the public generator can produce.

## What is worth pursuing

The useful hypothesis is **one destination takes most requests while the
remaining requests keep exploring many servers**. It is more specific than
“many servers” or “all ACKs come from one server.”

Plausible explanations still include an intentionally weighted service,
preferred-server affinity with periodic exploration, or a mixture of a fixed
destination workload and another rotating workload. A malfunctioning selection
policy is also possible. The current log cannot choose among them or assign an
egg ID. Old inventories show `.224` contacted by multiple clients, so “one
unusual client alone” is not established either.

The next useful measurement is an exact **request-only source-port × server
histogram in successive windows**, with per-client hot/other totals and
explicit unknown counts. That would distinguish a shared preference across
clients from one heavy client, and sustained skew from a temporary phase.
Learn the candidate prefix and destination at runtime; the literal addresses
are evidence labels, not stable claim identifiers. There is no evidence yet
for choosing a precise detector threshold or submitting this as an egg.

## Reproduce

From the repository root (the existing simulator binaries and archived WASM
are hashed in `summary.json`):

```sh
mkdir -p runs/akamai-investigation
target/release/competitive_net_sim run-world runs/submit/run3/akamai-analysis/balanced-control.toml --program runs/submit/run3/switch.wasm --team-log runs/akamai-investigation/balanced.team --log runs/akamai-investigation/balanced.simlog
target/release/competitive_net_sim run-world runs/submit/run3/akamai-analysis/fixed-peer-control.toml --program runs/submit/run3/switch.wasm --team-log runs/akamai-investigation/fixed.team --log runs/akamai-investigation/fixed.simlog
target/release/simlog_dump runs/akamai-investigation/balanced.simlog --run3-oracle > runs/akamai-investigation/balanced.jsonl
target/release/simlog_dump runs/akamai-investigation/fixed.simlog --run3-oracle > runs/akamai-investigation/fixed.jsonl
python3 runs/submit/run3/akamai-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
```

The decoder checkout supports tag 57. The destination pipeline in its
`run3_discovery.rs` is unchanged from the recorded logger build `bc1c79a`.
Source inspection establishes host-ingress-only counting, exact IP lookup,
and independent destination counters; discovery's bounded pair export is a
different mechanism. Truth 3 reports 750 exported pair rows and 521 omitted
rows globally. S2 learns 270 IPs / 490 pairs (below 350 / 512 limits), while
S7 reaches those limits. Its small exported server inventory must not be
interpreted as disappearance of the remaining servers.
