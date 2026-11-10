# our_logger: possible improvements

Not built yet. All figures come from truth run 1 (`runs/submit/run1/team.log`,
the hidden grid, 64,509 B, full to the 64 KB cap). They were measured by
decoding that log again under each proposed rule.

## Where the bytes go (run 1)

| Record   | Bytes  | Share | Records | Rows  | Of which headers |
|----------|-------:|------:|--------:|------:|-----------------:|
| TRAFFIC  | 25,722 | 39.9% | 578     | 2,854 | 2,890            |
| LINKS    | 13,066 | 20.3% | 578     | 1,696 | 2,890            |
| MINTTL   |  8,290 | 12.9% | 578     | 1,800 | 2,890            |
| LATENCY  |  7,285 | 11.3% | 233     |   680 | 1,165            |
| PAIRS    |  4,720 |  7.3% |  88     |   535 |   440            |
| ROUTES   |  1,995 |  3.1% | 141     |   430 |   705            |
| the rest |  3,431 |  5.3% |         |       |                  |

LATENCY is written last, into whatever room is left. In run 1 that room
held only the even windows from 2 to 32 s. All 39 windows would have taken
about 17.8 KB. So a smaller LATENCY does not free room for other records
in this run: it gives full time coverage in fewer bytes. In the 24 KB
claim build, the room it saves would go to other records.

## Making LATENCY sparse

| Design | Run 1's 16 windows | All 39 windows (est.) | vs. full 17.8 KB | Code to change | What is lost |
|---|---:|---:|---:|---|---|
| Now: every port, every second | 7,285 B | ~17.8 KB | — | — | (the cap cuts the odd windows and everything after 32 s) |
| **A.** Rows with p99 > 4×p50, plus min / median / max of p1, p50 and p99 per port, every 10 s | 4,608 B | ~4.7 KB | −74% | New record type (encode and decode). Each switch keeps a port's values across seconds for the median. Changes to `print` and `log_views` | When a spike happened inside the 10 s range |
| **A′.** As A, one summary for the whole run | 1,257 B | ~1.4 KB | −92% | As A | All timing except for the spike rows |
| **B.** Rows with p99 > 2×p50, plus every port at 10, 20 and 30 s | 1,749 B | ~2.2 KB | −88% | A few lines in `report_latency`; the format and readers stay as they are | Windows with no spike, except the 10 s snapshots |
| **B′.** As B, but the test is p99 > 2×p1 | 1,833 B | ~2.4 KB | −86% | As B | As B |
| **B″.** As B′, or fewer than 8 keepalives heard | 2,369 B | ~3.7 KB | −79% | As B | Nothing egg 21 needs |

What the filters catch in run 1:

- p99 > 4×p50 flags only S6→S7 and S12→S13.
- p99 > 2×p50, and p99 > 2×p1, also catch S3→S8 and S5→S10 (p99 1.1–1.5 ms
  against a 0.55 ms median).
- **Comparing p99 to p50 misses a link that stays congested.** On S12→S13,
  the windows ending at 6 s and 12 s had a p50 of 22 ms and 17 ms and a p99
  of 80 ms and 63 ms. The median rose with the queue, so the 4× rule skips
  them. Comparing to p1, which is about the bare propagation delay,
  catches them.
- All the rules correctly leave out S2→S1, S13→S14 and S14→S13. They sit
  at a constant 25–30 ms, which is long propagation, not queueing.

Costs that apply to every sparse design:

- **Egg 21** (`examples/our_detectors/egg21_broken_link`) falls back on
  trailing windows with a count of 0 when a `SILENT` record is lost. A
  filter on delay drops exactly those rows (18 in run 1). B″ keeps them.
- **`print`'s link-load rebuild** adds 64 B × count for keepalives. With
  windows missing, its error column reads about 640 B/s per port too low.
- `capacity.rs` (the topology view) gets (switch, port) → neighbour from
  any LATENCY row. The 10 s snapshots in B, or A's summaries, still give
  it every port.

Recommended: **B″**.

## Easy savings in the heavy hitters

Each one is a new tag with the old one still decoded, as LATENCY's tag
5 → 12 was. Readers see the same `Record`.

| Change | Saves in run 1 | Effort | Notes |
|---|---:|---|---|
| **MINTTL only on change**, plus every port every 10 s, as ROUTES already does | **7,136 B** (8,290 → 1,154) | Small: the change detection in `count_ttl` copies `count_routes` | 1,713 of 1,800 rows repeat the port's last value. This keeps the 1 s resolution the [user] chose: a TTL drop (a loop) is a change, so it is logged that second. A lost report hides a change for up to 10 s. A missing row would then mean "no change", not "nothing came in" |
| MINTTL port as u8 | +228 B after the above (1,800 B now) | Trivial | Ports are 0–3 or 100 |
| **LINKS port u8, bytes u24** (6 B → 4 B a row) | **3,392 B** | Trivial | Ports are 0–3. The most seen is 1.25 MB/s, and a u24 holds 16.7 MB. Saturate, never wrap |
| **TRAFFIC bytes u24** (8 B → 7 B a cell) | **2,854 B** | Trivial | The most seen is 1.42 MB per cell per second |
| Merge TRAFFIC, LINKS and MINTTL for one (switch, second) into one record | ~4,556 B | Moderate: a new tag holding three sections. They are made in the same timer, so they always travel together | 561 of 595 switch-seconds have all three. Each extra 5 B header becomes a 1 B count |
| DROPS port u8 | 63 B | Trivial | Not worth a tag by itself; do it with the others |

The first three together save about **13.4 KB of 64.5 KB (21%)**, with no
loss of information except MINTTL repeats.
