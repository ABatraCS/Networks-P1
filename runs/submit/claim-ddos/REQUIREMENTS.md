# Packaged DDoS requirements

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

