# Run-3 logger implementation

This is an opt-in replacement profile built from the combined design at
`docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md`. The old default and
claim profiles remain available. Do not use a legacy `switch.wasm` accidentally:

```sh
make logger-run3
make run3-unit
make run3-validation RUN3_CASES="heavy-mixed pause-qualified" RUN3_LOAD=3
```

`RUN3_TARGET` and `RUN3_OUT` can point to a scratch filesystem. Generated worlds,
WASMs, traces and audit JSON are local artifacts, not source files to commit.
Controlled worlds approximate observed traffic; they are not hidden truth worlds.
The suite exits nonzero for numerical failure **or missing required coverage**.

## What is recorded

- Every learned destination IP has continuous packet/byte counters, within the
  shared 350-IP identity bound. Exact cumulative snapshots are exported every
  **8 seconds**, plus a final snapshot. These are tracked contributions since
  effective table installation, not retroactively reconstructed all-run totals.
  Unknown destination packets/bytes are separate; pair-cap exhaustion does not
  prevent destination learning. Report gaps are not zero traffic.
- Basic physical app-port source ingress and offered-to-host packets/bytes are
  exact cumulative **4-second** snapshots, plus final totals. Observed source-IP
  to app-port mappings allow attribution without assigning customer names online.
  Multiple IPs can share a port; mappings themselves remain best effort.
- Equal-to-highest/below-highest sequence observations are per app ingress port,
  cumulative, with nonzero rows each second and all ports at the final cutoff.
  They are not definitive echo/retransmission classifications.
- Nonzero transport-port ingress/egress packet counts and arrival TTL >64/>66
  (before this switch decrements TTL) per physical input port are exported as final cumulative totals with covered
  zeros. Transport-port values are not collected as sets in this allocation.
- Camera selection reserves two of eight slots for **S6 p101 (Cam-B) and p102
  (Cam-A)**. Their source IPs are learned from observed TCP data, bypassing steady
  traffic qualification and score ranking. The remaining six slots rank qualifying
  steady TCP sources by exact traffic score. Selection freezes at 13 seconds;
  unresolved reservations remain empty and are logged explicitly. Each attachment
  contributes its smallest learned TCP source IP, not every host in a multi-host
  app. These fixed attachments must match the world; IP addresses are not fixed.
  `[15,25)` histories show
  data emission and receiver-switch queue offers for the same source IP; all data
  protocols from that IP are counted, not just TCP. ACKs are excluded. Source and
  receiver observations can be independently missing. Camera slots are installed
  once, not deleted/reinstalled on retries; a lost install remains missing.
- Fortnite selection detects at least nine consecutive covered quiet 100 ms
  bins, bracketed by covered ten-bin windows with at least 20 exact UDP packets
  each. It checks every 100 ms, catching pauses across second boundaries. Missing
  observations break a qualifying window; stopping without later traffic does
  not qualify. Histories use the existing logarithmic codec, with explicit
  validity and bounded retrospective delivery. An independent exhaustive-window
  oracle verifies this rule, including shifted pauses and the shorter-pause negative control.
- CAPACITY, DROPS, topology/keepalive observations and LATENCY remain. Bulk old
  customer detail, ROUTES, size samples, old burst summaries and LINKS output are
  replaced in this profile. There are no dedicated pair-volume counters.

The controller samples continuously and starts network batches on staggered
2-second slots. It sends at most one bundle per callback, carrying remaining
records forward to subsequent callbacks. Reports flood with sequence deduplication
so a congested direction can be bypassed. A tested beacon-parent tree was removed:
a fast reverse-direction beacon does not establish usable forward report service.
Customer forwarding is unchanged. Delivery remains best effort; complete native
queue drain is not proof that the collector received every report.

The normal final measurement is near 39 seconds, with the actual callback offset
recorded. A missed callback can recover through 39.5 seconds; missing coverage is
never relabeled as a normal cutoff. History finalization survives a skipped
39.7-second callback. The unobserved run tail is explicit. Final cumulative chunks
are sent once; the collector still suppresses byte-identical duplicate final
chunks after successful writes. All 13 controlled replays have finished: five
have complete required coverage and eight stress/degradation cases are incomplete.
Received values pass the independent numerical oracle. This checkpoint is not
ready for a truth run; see [TEST_RUNS.md](TEST_RUNS.md) for hashes, results and
remaining final-report and log-budget issues.

## Log priority and timestamps

Pair identities remain useful but lower priority: their **global log budget is
4,096 encoded bytes**, including pair headers and inline address definitions. Discovery still learns up to 512 pair/class identities per switch;
`PairCoverage` reports how many rows were logged and omitted. This is an explicit
inventory sample, not a claim of complete pair visibility.

All IP-bearing run3 reports still carry full IPv4 addresses over the network.
At the logging switch, one **512-entry exact-IP dictionary** is shared by pair
inventory, destination totals, source-port mappings, camera selection/pin maps
and camera histories. This output dictionary is independent of each switch's
350 live identities. Once full it retains existing IDs and writes other IPs as
customer/host literals or full IPv4, never as unknown or an aliased ID.
See [the exact wire format](RUN3_DICTIONARY.md) and
[truth-run capacity evidence](RUN3_IP_CAPACITY.md).

Ordinary new records preserve 10 KiB for later records; history writes preserve
12 KiB. Final cumulative snapshots can use that reserve while leaving 2 KiB.
Small coverage/selection records have priority. LATENCY uses the existing final
flush. The collector reports skipped record counts. The independent audit checks
actual coverage as well as complete decoding and the 65,535-byte cap.

Exact cumulative record cutoffs are `tick * 100,000,000 + offset_ns`. Histories
use nominal grid labels and per-switch measured sampling-offset bounds. Missing
callbacks invalidate bins. The independent audit derives count envelopes from
those recorded timestamp bounds; it does not apply an arbitrary count tolerance.
If the bounds cannot resolve a selection decision, that ambiguity is reported.

See [RUN3_RESOURCES.md](RUN3_RESOURCES.md) for the real TinyVM/ABI budget and
[FINE_SERIES_FORMAT.md](FINE_SERIES_FORMAT.md) for history details. The exhaustive
requirements/test matrix is in [worlds/run3-validation/README.md](../../worlds/run3-validation/README.md).

## Tag 51: exact cumulative and inventory records

Header: `[51, subtype:u8, switch:u8, tick:u16le, offset_ns:ULEB64, row_count:u8]`.
Offsets must be below 100 ms. ULEB encodings must be canonical and fit u64.
Full IPs are little-endian u32; ports are little-endian u16. Exact totals never
wrap or saturate in the encoding. Each field below marked `v` is ULEB64.

| Subtype | Row | Meaning |
|---|---|---|
| 0 | src:u32, dst:u32, class:u8 | Observed directed pair/class; globally budgeted |
| 1 | dst:u32, packets:v, bytes:v | Tracked destination contribution |
| 2 | port:u16, source_packets:v, source_bytes:v, host_offer_packets:v, host_offer_bytes:v | Basic cumulative traffic |
| 3 | port:u16, nonzero_in:v, nonzero_out:v, ttl_gt64:v, ttl_gt66:v | Legacy post-decrement interface observations; decode only |
| 13 | same fields as subtype3 | Current interface observations: arrival TTL >64/>66, before this switch decrements it |
| 4 | port:u16, equal:v, below:v | Cumulative sequence observations |
| 5 | ten v fields, row_count=1 | Generation, learned IPs, learned pairs, full attempts, untracked pair packets/bytes, unknown destination packets/bytes, flags, collector skipped records |
| 6 | IP:u32, score:v | Network-only camera candidate |
| 7 | IP:u32, score:v | Collector selection; logged once and rebroadcast for delivery |
| 14 | port:u16, present:u8, optional IP:u32 | S6 p101/p102 reservations: S6 sends candidate control; collector logs final resolved/missing map once. Presence is 0 or 1. |
| 8 | four v fields, row_count=1 | Candidate/selected/rejected IP counts, collector skipped record count |
| 9 | min_offset_ns:v, max_offset_ns:v; row_count=1 | Measured sample-time bounds; inverted means unavailable |
| 10 | src:u32, port:u16 | Observed source attachment association |
| 11 | bytes:v, logged_rows:v, omitted_rows:v; row_count=1 | Global pair-inventory log coverage |

Status flags: bit 0 generation exhausted, bit 1 a malformed/missing snapshot was
observed, bit 2 identity capacity rejections occurred. Failed insertion attempts
are not unique missing identities and are not network drops. Cumulative retries
replace previous totals; they must not be added together.
