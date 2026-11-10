# Simple Sync: quiet first, then traffic

**For either Sync source at S1: at most 3 TCP data packets initially, then at least 150 more.** Both sources are counted independently by exact source IP. Both results are retained; either qualifying source makes the detector return true. Prepared locally, not submitted.

## Requirements versus truth observations

| Exact criterion | Truth 1 | Truth 2 | Truth 3 |
|---|---|---|---|
| **S1 host ingress; exact source IP; either source qualifies** | One Sync separately tracked; second inferred in older analysis | Both Sync ranges separately visible | Both Sync host ports 101 and 102 visible |
| **≤3 packets from startup to ~15 s** | Tracked Sync: 0 | Both: 0 | Both: zero positive-size traffic through the ~16 s snapshot |
| **≥150 additional packets from ~15 to ~35 s** | Tracked Sync: about **188** | About **232 / 216** | Already **193 / 211 by ~32 s**; therefore enough by 35 s |
| **Count positive-size TCP Data only** | Includes first unnumbered data packet | Same | Excludes zero-byte startup announcements; ACKs do not count |
| **Only two usable cumulative snapshots required** | Older per-range counts, not this log format | Held per-range estimates, not this log format | Exact port totals at other cutoffs; no complete per-IP replay |

The 3-packet allowance and 150-packet activity floor are chosen thresholds. `50 × 20 = 1,000` assumes continuous sending; Sync instead sends short bursts. A 1,000-packet minimum would reject the observed sources. There are **no burst-width, cadence, repetition, volume-consistency, destination, ACK, or drop requirements**. One large later burst or steady later traffic can qualify.

The old, stricter Sync candidate remains in `examples/sync_late_start/`; claim 23 won no egg with that earlier pair. This simpler pair has not been submitted. Ordinary configured late-start traffic can also match.

## Measurement

All counting is local at S1, before queue admission, per full source IPv4 address. Multiple source IPs sharing a host port remain separate. A different early-active source does not disqualify either Sync. Multiple streams using the same source IP combine. TCP retransmission attempts count; UDP, ACKs, transit packets and zero-byte announcements do not.

Only two cumulative snapshots matter. Normally they arrive near **15.002 s and 35.002 s**. The first usable snapshot in **[15,17) s** ends the early phase; the first usable snapshot in **[35,39) s** ends the later phase. Their actual timestamps are logged. A delayed first snapshot extends the required quiet period conservatively. Missing intermediate samples do not matter; without either boundary snapshot the detector cannot qualify. This is controller-timed observation, not an exact wall at 15.000000 s.

128 exact source slots use 32 four-way buckets, without eviction. A fifth colliding source excludes that whole bucket; other buckets remain usable. Full-key comparisons prevent colliding IPs from being merged. Sources first appearing after the early snapshot have a measured early count of zero when the bucket remained valid. Counter decreases, changing keys, conflicting records or truncation reject the log.

One `SYS1` record contains a **24-byte header plus 20 bytes per valid source**: **64 bytes for two sources**, maximum **2,584 bytes**. It retains every valid observed source, including nonqualifying distractors. The two fields per source are early packet count and additional later packet count. No reports, punts or per-second history are needed. Counter input and log output fit the 4,096-byte callback budgets in the tested 36-port envelope.

## Build and short checks

```sh
make -C examples/sync_simple check
python3 scripts/analyze-sync-simple.py --decoder-root /tmp/networks-fortnite-review-5670e37
```

**15/15 simulations, 4/4 raw-trace audits, 5/5 native tests and 4/4 detector-WASM boundary cases passed.** Both Syncs qualify independently in the dual-source fixture (0 early, 200 later each). Tests also cover one source starting early while the other qualifies, either source alone, same host suffix across different prefixes, three versus four early packets, late steady traffic, one burst, weak later traffic, UDP, never starting, continuous activity, collisions and delayed callbacks. Small later totals from separate sources cannot be pooled to reach 150.

The models are same-author behavioral controls, not hidden claim worlds. Raw audits compare both counters with packet ingress for each logged source; they allow 100 µs for event ordering. Historical evidence is saved in `runs/sync-simple-validation/TRUTH.json`; all three logs decode fully, but these are retrospective checks, not executions of this detector on hidden truth.

The tested pair and source archive are preserved in `runs/sync-simple-validation/prepared/`.
