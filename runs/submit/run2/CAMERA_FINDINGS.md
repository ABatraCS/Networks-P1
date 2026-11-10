# Run2 camera behavior

Read after `submissions/run1/FINDINGS.md`, especially finding 6.

## Result

Both cameras burst together over S6 p2 -> S7 p1 (10 Mbit/s).
Cam-A has roughly 69% fewer packets observed at its peer than sent;
Cam-B has approximately matching sent/peer/ACK counts. This reverses
which camera was disadvantaged in the run1 findings.

## Endpoint evidence, seconds [0,39)

| Camera | Sender | Peer at S7 | TCP packets sent | TCP packets offered to peer | ACKs received at sender |
|---|---|---|---:|---:|---:|
| Cam-A (c20) | 10.31.27.44, S6 p102 | 10.59.113.214 (c45) | 6,786 | 2,122 | 2,120 |
| Cam-B (c9) | 10.19.251.119, S6 p101 | 10.17.224.158 (c31) | 6,335 | 6,304 | 6,303 |

Data packets are 1,000 bytes; received ACKs are 40 bytes. Both routes stay
S6 -> S7 -> host in the recorded route history. Both peers share S7 p102.
Peer identities come from address-map /32 entries and PAIRS, matched to
customers.txt /24 ranges; the printer labels them c31 and c45 because its
name lookup requires an exact range match.

These totals are **held estimates**, not exact packet ledgers: local traffic
cells are refreshed every 10 seconds and otherwise emitted on changes over
about 10% (with a one-packet floor). Receive counters measure traffic offered
to host egress, before queue drops. No S7 host-port drops are recorded, and
ACKs received at the senders independently agree closely with peer data counts.
Do not interpret the roughly 0.5% Cam-B discrepancy as proven loss.

Representative held rows at seconds 4-18 and 23-37: Cam-B sends 153 packets/s
and receives 153 ACKs/s; Cam-A sends 164 packets/s and receives 51 ACKs/s.
The endpoint flatness alone is not reliable subsecond timing evidence because
of the held encoding. The follow-up below independently verifies a 19-second
repeat using raw LINKS and DROPS, which are not held.

## Independent burst and drop evidence

Each camera's largest 100 ms bin contains 120,194-131,071 bytes
(9.62-10.49 Mbit/s averaged over that bin). Their peak bins coincide:
[0.0,0.1), [11.4,11.5), [20.9,21.0), and [30.4,30.5) seconds, one maximum
reported per summary window. S6 p2's offered-byte maxima coincide and contain
240,388-262,143 bytes: **19.23-20.97 Mbit/s on a 10 Mbit/s link**.
These are logarithmic bounds, not exact values.

Both cameras are active in 27/100, 26/100, 26/100, and 24/90 bins in the
four windows. This demonstrates concentrated traffic rather than smooth
constant-rate sending; summaries do not preserve every bin or prove a period.

S6 p2 records **4,699 customer packet drops**, zero report drops, across all
39 seconds. Typical seconds have 114 drops; the maximum is 176 (seconds 1
and 20). The endpoint deficit is approximately 4,695 packets combined,
consistent with these drops but not an exact reconciliation of held counters.
Drops are port-wide, so the log does not directly label their camera.

S7 measures only 1.73 Mbit/s mean incoming load from S6, with a 2.14 Mbit/s
one-second peak. Low average utilization therefore does not rule out congestion.
Keepalive p99 reaches 15.05 ms S6 -> S7 versus 0.55 ms in reverse.

## Interpretation and limits

High confidence: synchronized camera peaks overload the shared outgoing link
within 100 ms bins; actual port drops occur; Cam-A has a large delivery deficit
while Cam-B largely gets through. Burst-driven queue overflow is strongly
supported. Exact queue depth, finer burst shape, scheduling/order effects, and
why Cam-A bears most of the loss are not identifiable here. This is not proof
of a named hidden egg, deliberate per-camera policing, or a configured shallow
queue. Run1's Cam-B-specific conclusion must not be carried into run2.

All 50,490 bytes decode (2,347 records); S6 and S7 each have all 39 traffic
seconds. The final burst window [30,39) is flagged partial; the earlier three
have flags=0 and all 15 switches reporting. Nothing here describes [39,40).

## Reproduce

```sh
cargo build --release --manifest-path examples/our_logger/Cargo.toml --bin print
examples/our_logger/target/release/print runs/submit/run2/team.log --names runs/submit/run2/customers.txt --detail
```

Relevant printer sections: burst summaries; customers; endpoint traffic by
protocol and second; routes; link capacity/load; egress drops; latency.

## Deeper follow-up: raw counters, timing, and competing explanations

### The 19-second repetition is real at one-second resolution

Decoded the original records through `addressed::normalize`, before
`held::filled`, and inspected LINKS/DROPS directly. Every overlapping pair
of seconds t and t+19 (t=0..19) has identical link bytes and drops.
See `camera-link-seconds.csv` for all 39 raw observations.

| Second in the 19-second pattern | Bytes arriving S7 from S6 | S6 p2 drops |
|---|---:|---:|
| 0 | 266,000 | 139 |
| 1 | 267,000 | 176 |
| 2 | 266,000 | 141 |
| 3 | 221,000 | 114 |
| 4 through 18 | 204,000 each second | 114 each second |

This repeats at seconds 19-37, then second 38 matches second 0.
It is not caused by 10-second endpoint refreshes. It is compatible with a
shorter traffic cycle beating against one-second measurement boundaries;
it does not prove that the application itself has a 19-second on/off cycle.

A **950 ms cycle is a useful hypothesis**: the four recorded camera peak
starts are 0, 12*0.95, 22*0.95, and 32*0.95 seconds. The four maximum-drop
bin starts (1.0, 10.5, 20.0, 31.4) are 50 ms after 1, 11, 21, and 33 such
cycles. Twenty cycles equal 19 seconds. These are bin-alignment fits, not
observed exact burst starts; shorter submultiples or other schedules are
not excluded. The summaries retain only each window's earliest maximum,
not a complete sequence of bursts. Neither burst duration nor phase offset
between the cameras is recoverable exactly.

### Loss concentration and consistency across windows

| Window | Cam-A sent / ACKs received | Cam-A ACK ratio | Cam-B sent / ACKs received | Exact S6 p2 drops |
|---|---:|---:|---:|---:|
| 0-10 s | 1,804 / 561 | 31.1% | 1,683 / 1,683 | 1,254 |
| 10-20 s | 1,703 / 539 | 31.7% | 1,593 / 1,560 | 1,165 |
| 20-30 s | 1,740 / 532 | 30.6% | 1,619 / 1,653 | 1,229 |
| 30-39 s | 1,539 / 488 | 31.7% | 1,440 / 1,407 | 1,051 |

Endpoint counts remain held estimates; ACKs can cross window boundaries,
so Cam-B's ratio exceeding 100% in one window is not an error or duplication
claim. Cam-A's deficit is persistent, not confined to startup. Roughly 99.3%
of the estimated combined sender-to-peer deficit belongs to Cam-A.

Across the full run, raw link ingress is 8,426,000 bytes, exactly the sum
of the two reconstructed peer TCP-byte totals (6,304,000 + 2,122,000).
If represented as their observed 1,000-byte packets, 8,426 arrivals plus
4,699 drops account for 13,125 packet attempts, only four above the held
sender total of 13,121. This is a strong consistency check, not a proof that
every individual drop has been attributed. The observed camera routes are
the only recorded S6 data routes using p2.

The long flat stretches show 204 delivered packet-equivalents and 114 drops
per second: roughly 35.8% aggregate loss while receiving only 1.632 Mbit/s.
Both cameras' burst summaries have 103 active bins out of 390 (26.4%);
S6 p2 also has 103 active bins and 83 bins with drops. This is consistent
with overlapping bursts and recurrent overflow, not continuous saturation.
Equal active-bin counts alone do not establish identical activity masks.

### Queue interpretation: what can and cannot be inferred

A peak offered bin contains at least 240,388 bytes, but a 10 Mbit/s link
can serialize only 125,000 bytes in 100 ms. At least 115,388 bytes of that
bin's offered traffic therefore cannot be transmitted within that same
bin: it must be buffered or dropped. This establishes a real short-term
service deficit without assuming a queue size.

Keepalive delay is computed from packet arrival time, not delayed controller
processing time. The 15.05 ms observations therefore cannot be dismissed as
controller delivery lag. Relative to the 0.55 ms floor, the extra 14.5 ms
is equivalent to about 18,125 bytes of serialization at 10 Mbit/s, **if it is
queueing delay at that rate**. It is not a queue-capacity measurement:
keepalive timing/sampling and queue treatment differ from camera data, and
the source of all extra delay is not identified. Reverse keepalives remain
at 0.55 ms with 10 samples in every second. S7's forward keepalive counts
are irregular, including more than 10 in some windows, so their counts
must not be used directly as packet-loss ratios.

At second 0, explicitly emitted sender cells total 445 data packets;
raw downstream bytes represent 266 packets, and the port records 139 drops.
The 40-packet difference is consistent with substantial outstanding traffic
at that boundary (queue/transmission/propagation), conditional on aligned
counter boundaries and the same-path accounting above. This is further
reason not to assert a one-packet queue from the low average utilization.
It is not an independently measured buffer occupancy.

### Most plausible explanation and next discriminating evidence

Shared burst congestion with arrival-order, phase, or queue-allocation bias
is the best-supported explanation for the asymmetric outcome. Both camera
peaks approach one link's full rate, but their simultaneous combined peak
approaches twice its rate. Cam-B gets nearly all its traffic through while
Cam-A repeatedly loses most of its traffic. A small sub-bin ordering
advantage could produce this without explicit per-customer policing, but
the current data cannot distinguish ordering from queue configuration.

No recorded route change, shared-link outage, or sustained 10 Mbit/s load
explains the persistent pattern. A persistent propagation-delay increase
also does not fit the recurring 0.55 ms floor. TCP-labelled packets here
are simulator traffic, not proof of a conventional TCP implementation or
of AIMD behavior. Counts include attempts; no sequence ledger is available
to compute unique frames, retransmissions, or video quality.

For a next instrumented run, the most useful additions would be 1-10 ms
per-camera ingress and successful egress counts at S6 p2, per-camera drop
counts, and queue occupancy/high-water marks. Record both cameras in the
same bins. Those measurements would distinguish earlier arrival, different
queues, and retries; another per-second summary would not.
