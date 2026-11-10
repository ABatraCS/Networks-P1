# Dropbox-2: unchanged sending budget under loss

**Candidate, not submitted.** Detect a periodic TCP uploader on **S12 → S13**
whose sending volume stays steady while packets fail to reach its peer.

## Exact criteria vs. truth

| Detector requirement | Truth 1 | Truth 2 | Truth 3 |
|---|---|---|---|
| TCP source at **S12**, direct path to a peer at **S13**; match both IP addresses across endpoints | Dropbox-2 association in older pair/route logs | Same | S12 p106; peer S13 p102 inferred from older association |
| Compare **6–12, 12–18, 18–24, 24–30, 30–36 s**; retain cycles with **≥20 sent packets**; require **≥4 cycles** | 141 attempts per complete burst | 175 | 210; five cycles contain one burst each |
| Every retained cycle's attempt rate is **≥90% of the largest**; use actual elapsed time | Repeated 141-packet bursts | Repeated 175-packet bursts | Repeated 210-packet bursts |
| **≥3 retained cycles** have peer count **≤95% of source count**, AND source link counter increases by **≥10 queue drops** | Exact paired-cycle test not audited | Exact paired-cycle test not audited | Six active 4 s windows have 6.7–22.4% endpoint shortfall; shared-port drops occur in every 4 s window. Supports rule; new logger's 6 s cutoffs not replayed |
| **≥2 zero-attempt adjacent sample intervals** during 6–36 s, each **≤1.5 s** long | Explicit periodic quiet intervals, with some missing telemetry | Explicit quiet intervals | Periodic silence in 4 s totals; exact new one-second predicate not replayed |
| Endpoint cutoff mismatch **≤100 ms**, retained cycle duration **5.5–6.5 s** | Historical format | Historical format | Historical paired cutoffs match; new format not replayed |

The thresholds are chosen for this hypothesis, not assignment requirements.
Six-second cycles include the upload and its quiet period, giving delayed packets
time to arrive. No literal IP, packet size, or fixed 210-packet requirement.
The 10% band tolerates rounding and modest variation; the 5% deficit and three
lossy cycles exclude tiny or brief shortfalls. Quiet intervals exclude continuous
Backup traffic. This targets periodic uploaders, not all nonresponsive TCP.

## What this does and does not establish

Counts include retransmission attempts. Peer counts are **offered host egress**,
not application delivery. Queue drops are for the **whole S12 → S13 port**, not
just Dropbox-2. A deficit plus shared-port drops supports loss but does not give
an exact per-flow loss count. Delay can also contribute to a cutoff deficit.

An ordinary fixed-rate uploader can match. A demand-limited adaptive sender can
also match while its congestion limit remains above demand. Thus the claim is
**unchanged observed sending volume under loss**, not proof of disabled congestion
control. Known breathing-link congestion remains a possible complete explanation.
The S11 Dropbox senders also keep fixed budgets, but their different path is
outside this detector's scope. Switch placement and a roughly six-second demand
cycle are explicit assumptions; customer addresses are learned.

Evidence: [Dropbox comparison](../../runs/submit/run3/dropbox-analysis/FINDINGS.md)
and [Dropbox-2 audit](../../runs/submit/run3/dropbox2-analysis/FINDINGS.md).

## Build and short checks

```sh
make -C examples/dropbox_no_backoff check
```

Four native tests cover a positive, clean/backing-off/continuous negatives,
malformed/incomplete/conflicting logs, and TinyVM assembly. Three actual WASM
simulations check periodic lossy, periodic clean, and continuous lossy traffic.
These are same-author mechanism controls, not hidden-world validation.
Results: `runs/dropbox-no-backoff-validation/RESULTS.json`.

The logger samples cumulative counters once per second at 1–36 s. It requires
one valid snapshot per scheduled second, monotonic counters, a stable IP pair
and port, and complete paired profiles. There is **no 20 ms callback deadline**.
Missing/invalid profiles cannot count as evidence. Up to four profiles per side;
identity collisions on a host port exclude that profile.

S12 logs locally. S13 sends its profiles back twice; identical chunks deduplicate,
conflicting chunks reject. A profile is two 600-byte records: maximum detector
log **8 × 1,200 = 9,600 bytes**. One report per 100 ms callback keeps outputs
below 4,096 bytes. Missing report halves cannot produce a positive.

Built files:

- `target/switch/wasm32-unknown-unknown/release/dropbox_no_backoff.wasm`
- `target/detect/wasm32-unknown-unknown/release/dropbox_no_backoff.wasm`
