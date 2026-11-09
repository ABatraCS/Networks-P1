# Steam path load: truth runs 1, 2 and 3

**The low-rate phases have substantial spare capacity on S7–S12 in all three
runs.** Runs 1/2 measure that link directly. Run3 supports the same conclusion
by adding the host traffic whose observed run2 routes use it.

## Comparison

Percentages use the advertised **10 Mbit/s** capacity. Low phases are 0–12,
16–28 and 32 s onward; these are retrospective windows, not a detector rule.

| Truth | S7 → S12, low phases | S12 → S7, low phases | Evidence |
|---|---:|---:|---|
| 1 | **12.64–23.04%** | **0.506–0.919%** | One-second link arrival counters; forward second 3 missing |
| 2 | **15.84–28.64%** | **0.634–1.146%** | One-second link arrival counters, seconds 0–38 |
| 3 | **19.04–34.36%** | **0.762–1.375%** | Four-second host sums, using run2 route membership; range covers both source and receiver sums |

Run3's source-only forward estimate peaks at **34.3401%**; the corresponding
receiver sum peaks at **34.36%**. Both leave over **65%** of advertised capacity
unused in these windows. Steam's two host ports are at most **7.56%** forward
and **0.305%** reverse. All seven low windows are below the 70% threshold in
every reconstructed/measured relevant direction.

The shared forward link reaches about 100% during 12–16 and 28–32 s in runs
1/2. Run3's Steam source reaches about 10 Mbit/s and its peer's offered receive
rate is 9.994 Mbit/s over those windows. No relevant drops are reported, as
documented in the [claim table](../../../../examples/steam_headroom/README.md).
Saturation alone does not establish queue overflow.

## Which hosts contribute?

All **12 S7 host ports and 7 S12 host ports** were included in the inventory.
Run2 ROUTES records select three forward sources and their return traffic.
The selections recur at route refreshes, including seconds 10, 20 and 30.
Route bitmap bits 1–4 represent network ports 0–3; S7 p3 and S12 p0 connect
these switches. Longest-prefix matching excludes the Prime /32 from shoppers.

| Run3 ports | Host traffic | Treatment using run2 routes |
|---|---|---|
| S7 p104, p107, p109 | Amazon shoppers group 1, Steam, shoppers group 2 | Add to S7 → S12 |
| S12 p100, p104, p105 | Their three peers | Add to S12 → S7 |
| S7 p100, p108 | Amazon Prime, Login | Other link, toward S8 |
| S7 p101, p102, p103, p110 | Fastly, Cloudflare, Akamai, Vault's peer | Other link, toward S2 |
| S7 p105, p106 | Camera peers | Other link, toward S6 |
| S7 p111 | Unmapped host | Zero sent bytes in all nine windows |
| S12 p101, p102 | Dropbox peers | Other link, toward S11 |
| S12 p103, p106 | Backup, Dropbox-2 | Other link, toward S13 |

The complete per-port ingress and offered-egress counts, mappings and actual
sample times are in [run3-all-hosts.csv](run3-all-hosts.csv). Total host ingress
at S7 reaches 8.259 Mbit/s during low phases, but most of that is traffic such
as Cloudflare going elsewhere. Total switch traffic is not this link's load.

## Run3 window calculation

Rates in Mbit/s, rounded to three decimals. Forward = Steam + shoppers 1 +
shoppers 2; reverse = the three peers' ingress. Actual sample durations are
used, including the slightly late initial cutoff.

| Window (s) | Steam | Shoppers 1 | Shoppers 2 | Forward sum | Reverse sum |
|---|---:|---:|---:|---:|---:|
| 0–4 | 0.752 | 1.531 | 0.002 | 2.285 | 0.091 |
| 4–8 | 0.750 | 1.530 | 1.154 | 3.434 | 0.137 |
| 8–12 | 0.750 | 0 | 1.154 | 1.904 | 0.076 |
| 12–16 | 10.000 | 0.002 | 0 | 10.002 | 0.400 |
| 16–20 | 0.750 | 1.530 | 0.002 | 2.282 | 0.092 |
| 20–24 | 0.750 | 1.530 | 1.154 | 3.434 | 0.137 |
| 24–28 | 0.750 | 0 | 1.154 | 1.904 | 0.076 |
| 28–32 | 10.000 | 0.002 | 0 | 10.002 | 0.400 |
| 32–36 | 0.750 | 1.530 | 0.002 | 2.282 | 0.092 |

Summing the corresponding far-end host counters differs by at most
**0.008004 Mbit/s** forward across all nine windows. Window boundaries and
in-flight bytes can differ; the 10.002 source sum is offered traffic, not a
measurement of transmission exceeding capacity. Exact values are in
[run3-link-windows.csv](run3-link-windows.csv).

## What remains inferred

- Run3 does not record routes or complete inter-switch byte histories. The
  estimate assumes run2's observed route membership continues. Unobserved
  transit, route changes and control/header overhead are not added.
- Four-second averages cannot certify every one-second detector interval or
  exclude short congestion. Capacities are initially advertised values.
- Run1 does not separately count Steam's bytes. Run2's host route bitmap
  combines ports ≥102, so it does not independently establish whole-host-port
  load. Direct shared-link counters are stronger evidence than host sums there.
- In run2, forward source reconstruction differs from direct link counts by
  at most 0.040 Mbit/s. The named return-host sum undercounts by up to
  0.03872 Mbit/s; some S12 ingress is in the unattributed customer-0 bucket.
  We use direct link counts and do not assign that residual to a named flow.
- Drops are port-wide queue refusals, not per-flow loss. This analysis supports
  the spare-capacity hypothesis; it is not a truth-log pass of the new detector.

## Reproduce

```sh
python3 scripts/analyze-steam-load.py --decoder-root /path/to/run3-decoder
```

The decoder root supplies `scripts/run3-validation.py`. All three logs decode
fully: **64,509**, **50,490**, and **47,295 bytes** respectively. Inputs are
`submissions/run1/team.log`, `runs/submit/run2/team.log`, and
`runs/submit/run3/team.log`. [SUMMARY.json](SUMMARY.json) records their SHA-256
hashes, decoder/script hashes, route records, host inventory and coverage.
[run1-run2-link-seconds.csv](run1-run2-link-seconds.csv) preserves every link
sample and host reconstruction, including missing values.
