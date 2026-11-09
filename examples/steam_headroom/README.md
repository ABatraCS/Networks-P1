# Steam: unused capacity

**Idea:** Steam reaches near-full capacity, but often sends much less even when
its path has room and no recorded drops. **Won Egg 6 · Customer · Steam polite
downloader on claim 24 (+16 points, hard).** [Server reply](../../runs/submit/claim-steam-headroom/RESULT.txt).

## Claim rule versus truth

`P` is the highest two-second rate seen at **both ends in the same window**.
`A` is the average source rate over active, uncongested-looking intervals.
The metric is **P − A**. Rates below are Mbit/s.

| Claim requirement | Truth run 1 | Truth run 2 | Truth run 3 |
|---|---|---|---|
| Same TCP source/destination pair on **S7 → S12**; learn the addresses | Same pair observed; Steam's bytes are not separately tracked | Steam source at S7, peer at S12 | Source at S7 p107, peer at S12 p105 |
| **P ≥90% of path capacity**, sustained over two seconds | Shared link reaches **10**; individual Steam peak unavailable | About **10** on a 10 Mbit/s path | Source **10.000**, peer **9.994**, in four-second windows |
| Spare capacity during averaging: **each relevant port direction ≤70% loaded** | Measured link: forward **12.6–23.0%**, reverse **≤0.92%**; host load unresolved | Measured link: forward **15.8–28.6%**, reverse **≤1.15%**; Steam host traffic **≤6.56%**, whole-port load unresolved | Estimated link: forward **19.0–34.4%**, reverse **≤1.38%**; measured Steam host ports **≤7.56%** in all seven low windows |
| **Zero recorded queue drops** on both host ports and both ends of S7–S12, during the peak and averaging intervals | No reported link drops; Steam host ports not isolated | No recorded path drops in the existing analysis | **Zero across all 39 reported seconds**, including the high phases |
| **A ≤50% of P**, using at least **8 active one-second intervals** that meet the load/drop checks | Individual Steam average unavailable | Low-phase rate **0.624**; gap about **9.376** | Low-phase rate **0.750**; gap about **9.250** |

Run3's link estimate uses **all 19 host ports on S7/S12**, assigning traffic by
run2's observed routes. **Steam + both Amazon shopper groups** share S7–S12;
Cloudflare, Backup and the other hosts use other links. Summing the corresponding
receiver counters gives the same result within **0.0081 Mbit/s**. The estimate
assumes those routes persist in run3 and uses four-second averages. Run1 is
missing one forward-link sample (second 3). [Calculations and host inventory](../../runs/submit/run3/steam-load-analysis/FINDINGS.md).

The old logs support the pattern, but cannot verify every one-second check.
The averages above describe low phases; they are not a verified result from
this detector. Drops are **port-wide queue refusals**, not per-flow loss counters.
Ordinary changing demand can also match this hypothesis.

The logger's local 90% filter only saves log space; it uses the same threshold
as the peak check. There is no extra low-rate band, minimum-rate percentage,
consecutive low-rate streak, rate-agreement tolerance, or fixed cycle period.
Zero-traffic intervals are excluded from the average so silence alone cannot
lower it. At least eight active intervals are still required.

## Build

```sh
make -C examples/steam_headroom check
```

Submitted binaries (local) and hashes: [claim package](../../runs/submit/claim-steam-headroom/).
Older packages remain in their original directories.

**54/54 simulator cases, 3/3 raw-trace audits, 9/9 native tests, and 7/7
detector-only tests passed.** Results: [RESULTS.json](../../runs/submit/claim-steam-headroom/RESULTS.json).
The suite includes steady traffic, on/off pauses, congestion, drops, changed
addresses/rates, 90% boundaries, and the removed low-rate restrictions.
These are local hypothesis tests, not hidden-grader results.

[Implementation details](DETAILS.md) ·
[Run2 observations](../../runs/submit/run2/readable.txt) ·
[Run3 evidence](../../runs/steam-headroom-validation/truth-evidence.json)
