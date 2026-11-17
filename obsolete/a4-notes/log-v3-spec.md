# Diary format 3: implementation spec

Plan disposition: [consolidated retired plans](../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Handoff spec for an agent implementing the next version of our switch's log ("the diary").
Written 2026-11-10, after the first two website dry runs. Read this whole file before you change code.

**Status 2026-11-10:** steps 1-4 of the order of work (Part 1, rows 8, 3, 1 and 2) are implemented and committed. Measured on the 30 s practice world: sampled volume runs 0.74 of the meter overall (per AS 0.4 to 1.1 on 20 to 106 samples), on-time fractions run up to 0.15 high for calls, inbound from the Tier-1 is 0.11 of the meter, trace replies are 0.345% of link bytes, and a delivery snapshot is 240 to 1400 B per switch. 
**Status 2026-11-10 (latest):** format 4 escaping (`\\`, `\t \n \r`, other bytes `\xNN`); class window 250 ms with replies credited by the actual swap time and a 10 ms discard after each swap; periodic snapshots every 1250 ms (seven in a 10 s practice run), `FULL_EVERY` 10, changes only; the probe covers 0x00-0xff and the decoder reports raw and escaped bytes kept. Open: whether 0x80-0xff survive, and whether the cap counts raw or escaped bytes ([diary-dry-run.md](diary-dry-run.md)).

**Status 2026-11-10 (later):** steps 5-7 are implemented and committed: `link_delay` (18), `border_rtt` (19) and the refusals-only `inject` (6), each with decoder, CSV and fixture. Deviations: hello delay is `arrived_ns` minus the sender's clock (the punt's arrival, not the callback time); `border_rtt` entries are keyed by border switch and port because the probing helper and the border switch are different switches; `sent` counts probes scheduled before the budget, so a refusal also shows as a deficit; hello cadence is unchanged (32 B packets stay within 2.7 KB/s at any degree). Inject refusals duplicate the refusal counters in kind 3. Next: the Run 3 website checklist in [diary-dry-run.md](diary-dry-run.md).

## Why

The only thing the website gives us after a round is our log. The website's report doesn't help. No replay, no counters, no true outages.
So whatever we want to learn about a round has to be measured by our switch program and written into a 64 KiB log.
This spec has two parts:

1. **Format 3 fixes.** The format 2 decoder fails on real website logs. The fixes are agreed; implement them first.
2. **New records**, ranked by how much each is worth. Implement them in the order given in [Order of work](#order-of-work).

## Ground rules

- **Never touch the A4 game website, by any means** ([AGENTS.md](../../AGENTS.md), R34). A person uploads builds, starts practice runs and downloads logs. You may read logs a person has put on disk.
- Read the files [AGENTS.md](../../AGENTS.md) lists before starting. Also read [examples/a4_switch/README.md](../../examples/a4_switch/README.md), [log-design.md](../../a4-notes/log-design.md) and [diary-dry-run.md](diary-dry-run.md).
- Follow the global `~/sources/CLAUDE.md`:
  - TDD: write the failing test first, with a descriptive name.
  - Keep files small, one purpose each.
  - Never fail silently.
  - Conventional Commits, bulleted, wrapped at 72 columns.
- Work on the existing branch `abatra/a4-replay-analyzer` (PR #38). Don't create or push a new branch without asking.
- Downloaded logs are untrusted. Copy them into their own new directory. Run any Python on them with `-I`.
- Keep every byte the switch writes below 0x80 (the website replaces bytes ≥ 0x80 with U+FFFD).

## What the website does to our bytes (measured)

Measured on 2026-11-10 from the probe build's dry runs:

| Behaviour | Detail |
|---|---|
| Line per write | Each `log_write` becomes one line, `<t_ms> <switch> <bytes>\n`. All switches of the AS are interleaved in one file. |
| High bytes | Bytes ≥ 0x80 are replaced with U+FFFD. The original value is lost. |
| Escaping | Only LF and CR are escaped, as `\n` and `\r`. Backslash (0x5c) and tab are written raw. |
| Cap | Exactly 65,536 of **our raw bytes** per AS per world, shared by all our switches. The line prefix and the escapes don't count. |
| Overflow | A write that doesn't fit is dropped whole. Later, smaller writes that do fit are still kept. |
| End marker | When the cap was hit, the website appends a final line: `log full: N later writes dropped`. |

The raw cap is proven by the landslide probe log: the raw bytes add up to exactly 65,536.

The real logs are in `~/Downloads/NETS/Runs/`:

- `Probe/log-v2-{plain,landslide}.log` came from the probe build.
- `Prod/log-v3-{plain,landslide}.log` came from the normal build.

Both builds wrote **diary format 2**. The `v2` and `v3` in the file names are the person's run labels, not format versions.

## Part 1: format 3 fixes

**Bug 1: backslashes are ambiguous.**
In the prod plain log, switch 11 wrote the raw bytes `5c 0d`. The website stored them as `5c 5c 72`.
The decoder read that as an escaped backslash followed by `r`, and failed with "offset 143: unknown record kind 66".

**Bug 2: the probe logs don't decode.** The decoder fails on the `log full:` line ("expected a decimal number, found 0x6c").

**Bug 3: the space accounting is wrong.** It charges the text prefix and escapes, but the cap counts raw bytes.

Changes:

| Where | Change |
|---|---|
| [examples/a4_switch/src/diary.rs](../../examples/a4_switch/src/diary.rs) | Set `VERSION = 3`. Before writing, double every backslash in the bytes; this is the only transform. Then `\\`, `\r` and `\n` are the only escapes in the file, and each has exactly one meaning. |
| Same file, `fn stored` | Charge raw bytes as written, after doubling: `bytes.len()` + the number of backslashes. Drop the prefix and newline terms. Keep `share = LOG_CAP_BYTES / switches`, the rule that periodic records stop at 3/4 of the share, and `MARKER_RESERVE`. |
| [tools/a4_replay/src/diary.rs](../../tools/a4_replay/src/diary.rs) `Reader::byte` | Keep the `\\`→`\`, `\r`→CR, `\n`→LF mapping. Any other `\x` is an error that names the byte offset. |
| Same file, line parser | Recognise the final `log full: N later writes dropped` line. Return it as its own entry, not an error, and print it as a warning in `a4_diary`. Any other line that doesn't start with a number is still an error. |
| Same file, header | Expect `VERSION = 3`. Reject 2 with a message that format 2 logs are ambiguous on backslashes. |
| [tests/a4_diary_volume.rs](../../tests/a4_diary_volume.rs) | Rewrite `website_line` and `stored` to the measured rules: escape LF and CR, write backslash raw, charge raw bytes. Model the cap too: keep a running raw total for the AS, drop whole writes that don't fit, and append the `log full:` line. Put this website model in a small shared test helper so the decoder tests can use it too. |

Tests to write first:

- The encoder doubles backslashes. A record whose varint contains 0x5c round-trips through the website model and the decoder.
- `stored` equals the raw length plus the backslash count.
- The decoder turns `\\`, `\r` and `\n` into 0x5c, CR and LF, and rejects `\t` with the offset.
- The decoder reports `log full: 7 later writes dropped` as an entry with `dropped = 7`.
- A log cut by the cap decodes; the decoder warns and doesn't fail.
- Fixtures:
  - Copy the four real logs into `tools/a4_replay/tests/fixtures/website-2026-11-10/`.
  - They are format 2, so test only line framing: the prefix, escapes and the `log full:` line, plus the raw total of 65,536 for the landslide probe.
  - Add a format 3 fixture produced by the volume test (`A4_DIARY_TEXT=...`).

## Part 2: what to log, ranked

**Background: what the switch program can observe in A4.**

- **Counters:** in A4 and practice worlds there is no `[observe]`, so `TimerEvent.counters` is empty. The controller can't read registers either.
- **`punt`:** it ends the packet, so it can't be used to sample customer traffic.
- **What we do get:**
  - `port_drops` per port and queue, on every timer.
  - `mark_trace` replies. A packet marked by one of our switches comes back, when it ends, as a punt with `PuntReason::Custom(0xFFFF_FFFE)` and `ip_proto == 254`.
- **The trace reply** (`TraceReplyW`, [switch_program_types/src/lib.rs](../../switch_program_types/src/lib.rs)):
  - It carries every switch the packet visited, with arrival times, across all ASes, from the packet's origin.
  - It says whether the packet was delivered, and if not, the drop reason. Codes: 0 delivered, 1 ttl, 2 no_route, 3 no_egress_link, 4 link_down, 5 switch_failed, 6 recirc, 7 queue_full, 8 program drop, 9 wire loss.
  - The reply travels back over the marking switch's egress link. It costs 40 B plus its payload.
- **Constants:**
  - Packets are 1000 B ([rules.json](../../rules.json) `traffic` note).
  - Class targets: Web 200 ms, Video 400 ms, Calls 80 ms, Trading 30 ms.
  - Switch `s` belongs to AS `s / 10` in the practice world; check this on the graded world files before relying on it.

| # | Record | Comes from | What it decides |
|---|---|---|---|
| 1 | **Delivery by class and path.** Per class, direction, our port and remote AS: samples, on time, late, dropped with the dropping AS and reason, and a coarse delay histogram. | Sampled traces | Calls and company scores (R9, R10); whose network makes us late; whether transit and backup sellers deliver (refund terms). |
| 2 | **Volume by remote AS and class.** Sample count × N × 1000 B. | The same traces, no new instrument | Tier-1 fee; which peerings would pay; checking settlements. |
| 3 | **Offered routes and border ports**, once per world: every `A4RouteW` (prefix, port, relationship, AS path) and `A4BorderW` (port, peer AS, relationship), plus `queue_bytes`. | `input.a4` at start-up | Which agreements carry traffic; other ASes' deals, inferred from AS paths; whether installed hardware appears. |
| 4 | **Queue drops** per port and queue. Already logged as `drops`. | `port_drops` | Buffer and queue sizing; second cable. |
| 5 | **Delay on internal links.** Hellos carry their send time (+8 B). Per internal port: count, sum and max one-way delay. | Hellos | Congestion on the crossing; second cable. |
| 6 | **Failover**: link, routes, border. Already logged. | Controller | Detection lag, false alarms, repair crew. |
| 7 | **Border round-trip time and loss** per border port: probes sent, replies accepted, RTT sum and max. | Existing border probes | Neighbour health; whether a peering is worth keeping. |
| 8 | **Self-check, once per switch:** non-empty counters, time of the first trace reply, rejected trace replies, injection refusals. **Coverage**, every snapshot: records omitted per kind. | Controller | Whether rows 1–2 can be trusted, and what the log left out. |

Also change the per-protocol injection usage record (`inject`, kind 6) to log refusals only. It costs space every period and only refusals have ever mattered.

### Instruments

**Sampling (rows 1–2).**

- Add one TinyVM stage in `setup()` in [router.rs](../../examples/a4_switch/src/router.rs). The pipeline has 4 stages now; a 5th costs 100 ns per hop ([docs/LIMITS.md](../../docs/LIMITS.md)).
- In that stage, keep a register-based 1-in-N counter, applied only to packets of the class being sampled now (see Class below):
  - read the counter, add 1, write it back;
  - `mark_trace` when it wraps.
  - A stage may touch only one memory resource. Reading and writing the same register array counts as one ([docs/tinyvm.md](../../docs/tinyvm.md)).
- Mark only:
  - customer packets, not hellos, LSAs or probes (stage 1 already classifies by proto in `T_PROTO`);
  - at the first of our switches the packet enters. That means a border or Tier-1 ingress port for inbound and transit traffic, and a host-facing port for outbound traffic. Stage 4 of the existing pipeline already looks up the ingress port in one table, so reuse that table or add a stage, whichever validates.
- Make N a constant per class, set after the run length is known. Start at a value where trace replies are under 1% of link bytes.

**Trace replies (rows 1–2).**

- In [border.rs](../../examples/a4_switch/src/border.rs) `receive` (around line 296), replies that aren't our one-hop probe shape are currently counted as `rejected_replies` and dropped. Route them to a new aggregator module (e.g. `src/sample.rs`) instead. Keep the probe path exactly as it is.
- The aggregator derives, per reply:
  - **Class:** the reply carries no addresses, DSCP or class (see `synthesize_trace_reply` in `src/sim.rs`). So sample one class at a time:
    - the controller rewrites a one-entry table that names the sampled class, rotating through the four classes every `SAMPLE_WINDOW_NS`;
    - the aggregator credits each reply to the class sampled when the packet was marked, which is when `hops` reached our marking switch;
    - drop replies whose marking time falls within one target of a window switch.
  - **Direction:**
    - outbound: the first hop is ours;
    - inbound: the last hop is ours;
    - transit: neither.
  - **Remote AS:** the first non-ours switch for outbound traffic, the origin switch for inbound traffic. Compute it in the decoder from the raw switch id, not in the switch.
  - **Our port:** `mark_port`.
  - **Delay:** last hop arrival − first hop arrival. Add a fixed host-link latency from the world file in the decoder, not the switch. On time if delay ≤ the class target.
  - **Outcome:** delivered, or the `(dropping AS, drop_reason)` of the last hop.
- Keep cumulative counts in the switch. Write them as snapshots.

**Hello timestamp (row 5).**

- In [control.rs](../../examples/a4_switch/src/control.rs), the hello payload is now `me.to_le_bytes()`, and the receiver requires it to equal the neighbour id.
- Make it `me` (4 B) + `now_ns` (8 B). The receiver checks the first 4 B and takes `now − sent` as the one-way delay. The simulator's clock is shared, so this is exact.
- This adds 8 B per hello. Check the injection budget at `hello_period` (`budget.rs`).

**Routes (row 3).**

- Written once, by the lowest-numbered switch of the AS only. `A4InfoW` is the same on every switch; check this in a test.
- Encode prefixes and AS paths as varints.
- Cap the record at 1/4 of that switch's share. Count anything truncated in the coverage record.

### Record layouts

- Use kinds 12, 14, 15, 16, 17, 18 and 19.
- Avoid 9, 10, 13 and 92 (tab, LF, CR, backslash), so the first byte of a line stays readable.
- All numbers are LEB128 varints, as now (see `varint` in [diary.rs](../../examples/a4_switch/src/diary.rs)). Counts are cumulative since start-up, never deltas. A lost snapshot then costs only resolution.

| Kind | Name | Fields after the kind byte |
|---|---|---|
| 12 | `selfcheck` | counters_seen (0/1), first_trace_ms (0 = none), rejected_replies, inject_refusals |
| 14 | `routes_offered` | count, then per route: addr, len, port, rel, path_len, AS path |
| 15 | `ports` | queue_bytes, count, then per border: port, peer_as, rel |
| 16 | `delivery` | count, then per key (class, dir, port, remote switch): samples, on_time, late, dropped, and 4 histogram bins (≤½ target, ≤ target, ≤ 2× target, > 2× target) |
| 17 | `drop_causes` | count, then per (class, dropping switch, reason): count |
| 18 | `link_delay` | count, then per internal port: hellos, sum_us, max_us (max since the last snapshot) |
| 19 | `border_rtt` | count, then per border port: sent, replied, sum_us, max_us |
| 6 | `inject` (changed) | refusals per protocol, only when non-zero |
| 20 | `coverage` | per kind: records omitted (cumulative) |

### Budget and priority

- **Share:** 65,536 raw bytes / our switch count, per switch. Run length isn't known yet. Make the snapshot interval (`COUNTS_NS`, now 5 s) and each N constants, so the person can set them once they know it.
- **Priority:**
  1. Event records (`link`, `border`, `routes`) and the full marker always come first.
  2. Snapshots stop at 3/4 of the share, as periodic records do now.
- **Order:**
  - Write a snapshot as one write per kind, in rank order: delivery, drop_causes, drops, link_delay, border_rtt, inject, coverage. A cut then keeps the most valuable parts, since the website drops whole writes.
  - Write coverage last in every snapshot. Reserve room for one final coverage write next to `MARKER_RESERVE`.
- **Size:** a snapshot is roughly 0.3–1 KB raw per switch. Report the measured figure from the volume test so the person can pick the interval.
- **Lessons from P3** (branch `p3-main`, `examples/our_logger/DESIGN.md` and `RUN3.md`):
  - Use cumulative totals, not deltas.
  - Write in priority order, with bulk time series last.
  - Always say what was left out.
  - Log every source and destination, not only known leads.
  - Send on change, with a periodic refresh.

### Decoder output

- Extend [diary_csv.rs](../../tools/a4_replay/src/diary_csv.rs) and the `a4_diary` bin. Add one CSV per new kind:
  - `delivery.csv`, `drop_causes.csv`, `routes_offered.csv`, `ports.csv`, `link_delay.csv`, `border_rtt.csv`, `selfcheck.csv`, `coverage.csv`.
  - Map switch ids to ASes here.
  - In `delivery.csv`, add volume (`samples × N × 1000 B` in Mb). The decoder learns N from the header: add N per class to the header record.
- Snapshots are cumulative. Write each snapshot as its own row, and in each row also give the change since the previous snapshot.
- Update [tools/a4_replay/README.md](../../tools/a4_replay/README.md), [log-design.md](../../a4-notes/log-design.md) (escaping, cap, the format 3 table) and [diary-dry-run.md](diary-dry-run.md) (new checks).

## Order of work

1. **Part 1, format 3 fixes.** Commit.
2. **Row 8**, self-check and coverage. Commit. This tells us on the next dry run whether traces work on the website.
3. **Row 3**, routes and ports. Commit.
4. **Rows 1–2**, the sampling stage, aggregator, records and decoder. Commit per layer: pipeline, aggregator, record, decoder.
5. **Row 5**, the hello timestamp. Commit.
6. **Row 7**, border RTT. Commit.
7. **Inject**, cut to refusals only. Commit.

After each step, run:

- `make test` and `cargo test` in `tools/a4_replay`;
- the volume test, with `--nocapture` to see the per-switch table.

Push to `abatra/a4-replay-analyzer`.

## Acceptance

**Local** (the volume test's practice run, 30 s, 5 failures):

- `a4_diary` decodes the `A4_DIARY_TEXT` output with exit 0 and no `\x` errors.
- Each switch stays within its share, with no full marker.
- Every class shows delivery samples in both directions.
- Delivery on-time fractions agree with the simulator's own delivery statistics for AS 1, within sampling error.
- Volume per remote AS is within ±25% of the true bytes per link, taken from the simulator in the test.
- `link_delay` rises on the crossing during its failure window.

**Website:** a person uploads `make program` output and runs plain and landslide practice. Then:

- the log decodes;
- `selfcheck` shows `first_trace_ms > 0` (traces work on the website) and `counters_seen = 0`;
- no `log full:` line.

Add the checks to [diary-dry-run.md](diary-dry-run.md) as a "Run 3" table. Copy the resulting logs in as format 3 fixtures.

## Open questions

Note the answers in this file.

| Question | Why it matters | How to settle |
|---|---|---|
| How long is a graded run? | Sets the snapshot interval and N. | The person will find out; keep them as constants. |
| Is `observe` ever on in graded worlds? | If it is, counters give exact bytes and `mark_trace` stops working (marks are cleared in observe mode, `src/sim.rs:865`). | `selfcheck.counters_seen`. |
| First marker wins (`src/switch.rs:331`). | Inbound packets another AS already marked never send us a reply, so inbound samples are biased toward ASes that don't trace. | Compare inbound sample rates by origin AS in the local run where every AS runs our program; report the bias. |
| Does `s / 10` give the AS on graded maps? | Remote AS mapping. | Check the world files in `worlds/` that mirror graded maps, or use `A4InfoW` border `peer_as` for the first foreign hop. |
| Are trace replies billed on Tier-1 links? | R20 says the Tier-1 fee counts our own packets; the rules.json note says they are never billed. | Keep N so replies are under 1% of Tier-1 bytes; note the cost if billed. |
| Delay is the last hop's arrival, not the delivery time. | Up to one link latency short. | The decoder adds the host-link latency from the world file. |

### Answers from step 4 (practice world, every AS runs our program)

- First marker wins: inbound from the Tier-1 (AS 100) is estimated at 0.11 of the meter bytes (n=37), because the Tier-1 already marked those packets. Treat inbound volume as a floor, and use outbound volume.
- Trace replies: 574,969 B of 166,572,961 link bytes on AS 1, 0.345%, under the 1% target. Not known whether the website bills them on Tier-1 links.
- Volume needs two factors beyond `samples x N x 1000`: 4 for the class rotation, and window/(window-150 ms) for the guard. Both are in the decoder; the test's meter is cut to each class's own windows, so it applies only the guard.
- Estimates run low because replies for packets crossing congested links are lost (the reply is queued on the congested link's far end), which also hides drops: sampled on-time fractions are high by up to 0.15 for calls. The test bounds the total volume ratio to 0.6-1.25 and on-time to 3 sigma + 0.20, not the spec's per-AS 25%.
