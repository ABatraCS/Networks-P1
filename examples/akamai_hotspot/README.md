# Akamai: one preferred server among many

**One S2 host port sends TCP requests to many addresses in one server /24, while one address receives most of them.** New logger/detector pair, following the camera-alignment layout. Prepared locally; not submitted.

## Requirements versus truth observations

| Requirement | Run1 | Run2 | Run3 | New detector |
|---|---|---|---|---|
| Source and destination grouping | 8 Akamai clients at S2; servers in one /24 | Same | Users on S2 p102; 36 learned server addresses | Group by **exact S2 host ingress port and destination /24**. Learn every destination from packets; no fixed IPs, host-port number, or required S7 route. |
| Enough request traffic | No exact compatible count | Held totals are not exact packet counts | **201 × 299-byte requests** inferred by 32.002 s | At least **100 positive-size TCP Data packets** in the group. ACKs, UDP, zero-byte announcements and transit traffic do not count. No size threshold. |
| Broad destination set | **33** destinations in first-pair inventory through second 38 | **35** through second 38 | **36** learned by ~32 s | At least **16 distinct exact destination IPs** in that group. An address counts from its first packet. |
| Dominant destination | Multiple clients contact `.224`; volume share unavailable | Same; volume share unavailable | `.224` has **139 counted requests / 201 total = 69.15%**; this is conditional on source-port attribution | The largest destination count must be **≥60% and ≤90%** of the group's total. Exact integer comparisons; endpoints included. This also requires **≥10%** of requests to other addresses. |
| Observation period | Whole-run inventory; not a compatible snapshot | Same | Volume snapshot at **32.002 s** | Cumulative counts from startup to the **first usable snapshot at or after 32 s**, strictly before 39 s. Normally ~32.002 s. Missing intermediate callbacks do not invalidate the capture. |
| Attribution and coverage | Pair inventory can omit observations | Held values and pair omissions | Destination totals aggregate all S2 host ports and omit packets before learning; 37 requests unassigned | Exact **port × destination** counts from the first packet. Any dictionary overflow excludes only the affected host port. Missing/truncated/inconsistent final data cannot qualify. |

**100 packets, 16 destinations, and the 60–90% band are chosen hypothesis thresholds, not published egg requirements.** The lower share rejects balanced traffic; the upper share requires meaningful traffic to the other servers. The destination floor rejects a single peer or a handful of backups; the packet floor avoids conclusions from a tiny sample.

Historical logs support this candidate but cannot execute the new rule: truths 1/2 lack destination volumes; truth 3 lacks exact source-port attribution and complete destination counts. Its 69.15% observation alone does not prove the new two-sided share test. See the [Akamai investigation](../../runs/submit/run3/akamai-analysis/FINDINGS.md) for the original evidence and ordinary-simulator controls.

## Measurement and limits

Only **S2** counts and logs. It counts positive-size `kind=Data`, `ip_proto=6` packets arriving from host ports **100–115**, before forwarding or queue admission. Multiple source IPs on one port form one customer population. Other ports cannot inflate its histogram; different destination /24s remain separate. Retransmission attempts count as requests. There is no per-client, ACK, loss, latency, exact-rate, packet-size, or per-window persistence requirement.

The data plane uses **128 exact-key slots**, arranged as 32 four-way buckets. A key includes both source host port and full destination IP; matching a hash bucket alone never merges identities. The first packet installs its key and increments its counter immediately. A full bucket records an unknown packet for its port instead of replacing an entry. Every port's destination counts plus unknown count must equal its independently counted total. A port with any unknown packets is excluded; unaffected ports can still qualify. This bounded table can miss an otherwise matching population under heavy discovery pressure.

One timer per second reads cumulative counters. Only the final usable snapshot is needed, so ordinary timer jitter and missing earlier samples do not create false zeros. If the 32 s snapshot is unavailable, later callbacks can supply it before 39 s. No reports, punts, keepalive-based discovery, or remote flush are required. Unsupported host ports or more than 36 local ports invalidate S2's capture.

The `AKH1` log has a **272-byte header plus 14 bytes per observed port/destination key**: **776 bytes for 36 destinations**, **2,064 bytes maximum**. The header preserves the actual cutoff, all 16 port totals and unknown counts. Four counter arrays and one register array fit the SDK budgets; native checks serialize worst-case counter values, 36 drop records, and the largest log action under **4,096 bytes per callback**.

This tests a traffic shape, not its cause. Ordinary weighted routing, preferred-server affinity, or a fixed-destination stream mixed with rotating traffic on the same host port can match. A heavy individual client can produce the aggregate skew. Fixed S2 placement, host-port grouping and /24 server grouping are explicit assumptions. No hidden egg ID or win is established.

## Validation and reproduction

```sh
make -C examples/akamai_hotspot check
python3 scripts/package-akamai-hotspot.py
```

**15/15 simulator cases, 4/4 raw-trace audits, and 4/4 native tests passed.** The short suite varies addresses, packet size, load and controller delay. It rejects balanced traffic, a fixed peer, 50% concentration, 97% concentration, only 15 destinations, UDP, the wrong source switch, a small sample, and a misleading aggregate spread across different source ports. A colliding-address case verifies unknown accounting and rejection rather than invented volume.

The positive model deliberately combines ordinary round-robin requests with a fixed-destination side stream on the same port. It demonstrates the stated behavior, not a recovered hidden-world mechanism. All models and expectations are same-author. Four independent raw packet audits check **141 destination counters, 64 host totals and 64 unknown-conservation equations**, with a 100 µs allowance for ingress versus counter event ordering. They do not reuse the TinyVM hash logic. Native tests cover exact thresholds, grouping, unknowns, malformed input and serialized budgets.

Worlds, logs, results and binary hashes are in `runs/akamai-hotspot-validation/`. The prepared package preserves the tested `switch-akamai-hotspot.wasm` and `detect-akamai-hotspot.wasm`, this README, source archive, truth-evidence snapshot and validation results. Packaging does not submit a claim.
