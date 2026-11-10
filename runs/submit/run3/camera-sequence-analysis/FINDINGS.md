# Camera sequence composition and burst windows

Run3 raw log, fully decoded (47,295 bytes), November 8, 2026.
Source attachments: Cam-A S6 p103, Cam-B S6 p101. Sources are respectively
10.31.27.44 and 10.19.251.119. All measured camera data is 1,000 bytes.

## What can be separated

The log has exact data volume every four seconds and cumulative equal/below-
highest sequence counts every second. It does not preserve the sequence value
of each packet or a sequence-class histogram in each 100 ms bin.

For an ordinary single simulator flow at source ingress, below-highest or
equal-highest data is consistent with retransmission, since first sends advance
the sequence counter. That is a model-based interpretation, not a recorded
retransmission flag. Independent planted streams, resets, or wraps would break
it. Sequence zero is skipped by the logger, so its initial send/retries remain
in the remainder. All equal-highest camera counters are zero here.

## Exact four-second counts

Intervals are measured between callbacks approximately 2.002 ms after the shown
boundaries (the initial snapshot is at zero). Each cell is total attempts /
below-highest observations / remaining attempts. Remaining is NOT a proved
count of unique packets. Under the single-normal-flow assumption, it estimates
new sends, with the sequence-zero caveat above.

| Interval (s) | Cam-A: total / repeats / remaining | Cam-B: total / repeats / remaining |
|---|---|---|
| 0–4 | 820 / 420 / 400 | 820 / 310 / 510 |
| 4–8 | 656 / 420 / 236 | 656 / 310 / 346 |
| 8–12 | 656 / 420 / 236 | 656 / 310 / 346 |
| 12–16 | 656 / 420 / 236 | 656 / 310 / 346 |
| 16–20 | 720 / 484 / 236 | 720 / 329 / 391 |
| 20–24 | 756 / 498 / 258 | 756 / 310 / 446 |
| 24–28 | 656 / 420 / 236 | 656 / 310 / 346 |
| 28–32 | 656 / 420 / 236 | 656 / 310 / 346 |
| 32–36 | 656 / 420 / 236 | 656 / 310 / 346 |
| Total | 6,232 / 3,922 / 2,310 | 6,232 / 2,809 / 3,423 |

Typical windows: both emit 164 attempts/s. Cam-A repeats are 64.0% of attempts,
Cam-B 47.3%. The corresponding remainders are 59 versus 86.5 packets/s. Thus
equal attempt throughput and equal aggregate endpoint shortfalls do not imply
equal new-data progress. A retry already delivered earlier may time out because
its ACK is delayed; there is no per-packet timing trace here to assign causes.

## Burst timing, directly observed in [15,25) seconds

Both cameras have IDENTICAL encoded source histories in this window. Each row
is a maximal consecutive run of occupied 100 ms bins. Windows enclose observed
activity; they are not precise first/last packet timestamps. Packet counts are
log-code bounds, not exact counts.

| Enclosing interval (s), both cameras | Occupied-bin span | Packets per camera |
|---|---:|---:|
| 15.1–15.4 | 300 ms | 154–166 |
| 16.1–16.3 | 200 ms | 163–176 |
| 17.0–17.3 | 300 ms | 154–166 |
| 18.0–18.2 | 200 ms | 163–176 |
| 18.9–19.2 | 300 ms | 154–166 |
| 19.9–20.1 | 200 ms | 163–176 |
| 20.8–21.1 | 300 ms | 154–166 |
| 21.8–22.0 | 200 ms | 163–176 |
| 22.7–23.0 | 300 ms | 154–166 |
| 23.7–23.9 | 200 ms | 163–176 |
| 24.6–24.9 | 300 ms | 154–166 |

The bin starts alternate 1.0 and 0.9 seconds apart, consistent with roughly
950 ms recurrence. This does not prove exact 950 ms application timing.
We cannot label the leading or trailing portion of a burst as new versus
retransmitted from this log: sequence observations lack 100 ms attribution.

Reproduce from the repository root:

```sh
python3 runs/submit/run3/camera-sequence-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
```

The compatible decoder above is at commit 5670e37. `chunks.csv` and `bursts.csv`
are produced directly from the raw team log. No simulation, claim, or push.
