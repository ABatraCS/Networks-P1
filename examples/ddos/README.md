# DDoS candidate: distributed UDP burst to one destination

Build and check: `make check-ddos`. Recheck the original evidence with
`python3 scripts/analyze-ddos.py`.

This is a **local hypothesis, not a submitted or confirmed egg**. It measures
many active source addresses sending a sustained, small-packet UDP burst to
one exact destination at S2. The original logs show a candidate burst but do
not establish its source distribution. This detector collects that missing
information. A matching legitimate UDP flash crowd also triggers it; traffic
observations alone do not establish intent or denial of service.

The earlier [S2 UDP aggregate detector](../our_detectors/egg31_udp_flood_s2/src/lib.rs)
won no egg in claim 7. This implementation separates exact source/destination
pairs and checks simultaneous distribution, dominance, and persistence for the
same destination. It does not repeat the old switch-wide aggregate test.

## Evidence and requirements

Both raw archives fully decode: run1 **64,509/64,509 bytes**, run2
**50,490/50,490 bytes**. `runs/ddos-validation/EVIDENCE.json` retains hashes,
coverage, series, sampled pairs, and routes. Held totals are estimates.

| Property | Run1 evidence | Run2 evidence | Implemented requirement / limitation |
|---|---|---|---|
| Observation | S2 UDP rises by about 2,000 packets/s during seconds 15–29 | Home users `10.46.84.0/24` at S2 send the extra UDP | S2 host ingress, ports >=100; transit excluded |
| Protocol | Aggregate UDP component | UDP data; 64 bytes/packet | Nonzero-size UDP data only; no sequence-number predicate |
| Destination | Matching excess on S7's link from S2 | Source routes S2→S7 and S7 host port 101; prior port reconstruction associates that attachment with Fastly | Learn exact destination IP from packets; no literal address or fixed target-port match |
| Burst volume | About 2,000 extra packets/s, source identity unavailable | 2,500 packets/s in seconds 15–29; 4 boundary packets in bin 14 | At least 500 packets/s above baseline AND at least 4× baseline |
| Baseline | Low S2 background outside burst | No reconstructed Home-users UDP outside burst except boundary spill | Per-destination lower quartile over all 38 post-startup bins |
| Distribution | Not recorded per UDP source | Prefix aggregate cannot establish number of active UDP senders | At least 8 exact source IPs each sending >=5 packets in each qualifying second |
| Dominance | Unknown | Unknown | Largest individual source contributes <=50% of that destination's packets in each qualifying second |
| Packet size | Burst component consistent with 64 bytes | 64-byte UDP | Mean packet size <=256 bytes, a chosen scope limit |
| Persistence | About 15 seconds | About 15 seconds | At least 5 consecutive qualifying one-second bins for the same destination |
| Completeness | All S2 traffic seconds 0–38 present | All S2 traffic seconds 0–38 present | Every bin 1–38 must be explicitly covered; missing is unknown, never silence |

The route identifies a host attachment, not every packet's exact destination IP.
Pair samples do not have protocol or per-source counts. In particular, neither
truth capture proves the eight-source or dominance predicates. Run1 does not
name Home users in its counter dictionary. The observed addresses, 15-second
duration, 64-byte size, and exact 2,500 rate are not hardcoded.

The two original logs have a different format. They provide evidence; they
cannot be executed through this parser as an end-to-end truth validation.

## Exact decision

Ignore bin 0. For each destination, sort its 38 packet counts and take element
9 (zero-based) as baseline B. An absent destination in an explicitly complete
snapshot contributes zero. For each chronological bin, require:

```
packets >= B + 500
packets >= 4 * B
active_sources >= 8           # each source contributes >=5 packets in this bin
2 * largest_source <= packets
bytes <= 256 * packets
```

Five consecutive bins must all pass. Different destinations and gaps cannot
be stitched together. All arithmetic comparisons use widened integers.
This excludes a sustained all-run workload because its high rate becomes its
own baseline. Very long bursts occupying over three quarters of the measured
window may likewise be missed. The rule does not require exact onset, stop,
packet size, address block, or equality to the truth rate.

## Capture, integrity, and resource bounds

Only S2 accounts and logs, with no accounting punts or report transport. Every
matching packet is handled in TinyVM. The exact table has **256 pair slots**:
16 ways in each of 16 buckets, indexed by `((src+1) XOR (dst+1)) & 15`.
Both complete source and destination keys are checked. Slots never evict or
merge. The seventeenth colliding pair invalidates the capture even if another
bucket is empty. This remains a bounded-table false-negative limitation.

Full keys live in registers. Timer counters export only the destination key,
cumulative packets, and cumulative bytes for each slot. The controller uses
per-slot differences to compute each destination's totals, active-source count,
and maximum per-source count. Source keys cannot be replaced during a capture.

Each pair is limited to 268,435,455 cumulative bytes in the data plane; an
exceeding packet sets a sticky invalid flag and is not added to its counters.
Nonzero packet sizes bound packet counts by that same value. The invalid flag
counter is incremented once, preventing an overflow storm from growing it.
This bounds postcard's variable-length timer encoding, not merely log size.
The native ABI test fills every slot at its maximum and includes 16 ports with
maximum drop counters and two queues per port: **3,732 bytes** of timer input
and **338 bytes** for maximum snapshot actions, both below 4,096 bytes.

At absolute seconds 1 through 39, S2 writes a complete snapshot for the preceding
bin. Counter gaps, missing arrays, resets, changed exported destination keys,
arithmetic overflow, pair-capacity failure, and >16 destinations invalidate the
capture. Invalid capture writes an explicit invalid record and stops logging.
If the logger disappears, missing required snapshots reject the claim.

Maximum valid log: **39 × (8 + 16 × 20) = 12,792 bytes**, below the 24,576-byte
claim cap and the practice cap. At most 328 log bytes are emitted per timer.
More than 16 destinations observed over the whole capture is unsupported,
including ones that later go quiet.

## Wire format

Little endian; snapshots are concatenated with no extra envelope:

```
header: magic=0xd6:u8, version=1:u8, kind=1:u8, second:u8,
        destination_count:u8, reserved=[0,0,0]
entry:  destination_ip:u32, packets:u32, bytes:u32,
        active_sources:u32, largest_source_packets:u32
```

Kind 2 is an eight-byte invalid record. Bin numbers are 0–38. Unknown versions,
reserved bits, impossible counters, duplicate destinations, conflicting
snapshots, and truncation reject. Reordering and identical duplicate snapshots
are harmless. Parsing is bounded to twice the maximum valid log size.

## Worlds and validation

The [world catalog](../../worlds/ddos/README.md) records every YES, OFF,
near-miss, exploratory, and capacity case. Labels were written by the implementing
agent; they are **not independently authored or hidden-grader labels**. Generation
is deterministic, varies addresses and app order, and uses the public simulator.
The tests execute both real WASMs at loads 1.0, 1.25, and 1.5.

Controls include rate/phase/size changes, multiple source prefixes, single-source
DoS, one dominant sender with background noise, traffic spread across targets,
rotating destinations, sources taking turns, short bursts, steady demand, and
ordinary TCP traffic. A completely occupied exact table and a maximum-size log
are separate positive capacity tests; explicit over-capacity cases must reject.

Six full-trace audits independently reconstruct all destination snapshots from
source-ingress packet events, including negatives. They compare total packets,
bytes, active sources, and largest contributor. Boundary tests exercise the
actual detector WASM, including missing bins, corrupted records, rounding edges,
dominance, and continuous-window length.

An exploratory legitimate UDP flash crowd intentionally has the same observable
shape as the positive and triggers. Large-packet floods are outside the size
scope. A 300-source experiment exceeds the table and explicitly invalidates.
The older broad reconstruction puts the burst on one Fortnite-player host;
it is unscored and cannot validate distributed Home-users traffic.

Detailed results: `runs/ddos-validation/VALIDATION.json` and `RESULTS.txt`.
Prepared artifacts and immutable report copies are in
[`runs/submit/claim-ddos/`](../../runs/submit/claim-ddos/README.md).

Early four-way/512-slot trials exposed collision failures. Simply expanding
to 1,024 slots failed the timer input limit at startup. The final 256-slot
layout removes redundant exported source keys, increases associativity, and
bounds cumulative counters. Failed development trials are retained separately;
they are not included in the final success counts.

## Scope before spending a claim

This is an S2, small-UDP, transient many-to-one detector. It will miss floods
originating only elsewhere, TCP attacks, sufficiently large packets, too few
sources, very long floods, and cases obscured by table limits or missing
telemetry. It does not identify Fastly by behavior or prove a service outage.
It may match another destination's otherwise identical burst. Those are
explicit hypothesis choices, not established hidden near-miss requirements.
No claim ledger should change until an actual new reply arrives.
