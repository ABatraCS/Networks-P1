# Fortnite Lag Switch Claim Implementation Plan

> **For agentic workers:** Execute this plan inline with
> superpowers:executing-plans. This project does not delegate to subagents.
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a switch and detector pair that answers YES when a customer
port at S2 repeatedly goes silent for about a second and then sends the
held-back packets in a burst (local egg 36).

**Architecture:** One crate, `examples/lag_switch`, with two wasm builds. S2
counts UDP data packets per host port in the data plane, samples the counters
every 100 ms and logs each port's bins once a second. The whole rule runs in
the detector on the logged bins, so a threshold change needs no new switch
and the baseline can use the whole run.

**Tech Stack:** Rust 2024, `switch_program_sdk`, TinyVM text assembly,
`wasm32-unknown-unknown`, Python 3 for the test worlds.

**Spec:** None. The Design section below records the decisions, made in the
working session of 2026-11-08.

**Status:** Not built. Nothing here has run in the simulator or as TinyVM. The
evidence below comes from an offline Python replay, which Task 1 ports into the
crate so it can be reproduced.

## Design

Choices are tagged with who made them.

### What truth run 3 shows

The Fortnite-like UDP source on S2 app port 103 repeats a 5 s cycle. It sends
nothing for 1.1 s, then 9 packets in one 100 ms bin, then 64 to 69 in the next,
then 5 or 6 per bin. The burst is about the size of what the silence should
have carried, so this looks like a lag switch: traffic held, then released.
Sources: `runs/submit/run3/print.txt:82-532`,
`runs/submit/run3/FINDINGS.md:110-116`.

### Why not reuse `examples/udp_catchup`

That rule tests the shape of whole 1 s bins. Replaying run 3's series through
it, the rule passes at only 3 of 10 start phases on a 100 ms grid (0, 100 and
900 ms). A shift moves packets out of the bin being tested, and in 1 s bins the
amount moved is as large as the signal.

The earlier claim's failure can't be pinned on this. Its reply only said no egg
was won, we never confirmed claim 15 was that submission, and the truth runs
share one deal. Run 3 does rule out a wrong shape, and rules out a hash collision
for this deal. Start phase is the best remaining explanation, but it is
unconfirmed: run 3's holds again start at 0, 5, 10 and 15 s, so whether hidden
runs move them off whole seconds is unknown.

### The rule

| Term | Definition | Value | Who |
|---|---|---|---|
| Bin | Packets counted per S2 host port | 100 ms, UDP data only | [claude] |
| Hold | Maximal run of empty bins, with a known non-empty bin before it | at least 8 bins | [claude] |
| Release window | Bins starting at the first non-empty bin after the hold | 4 bins (400 ms) | [claude] |
| Baseline | Mean of known bins outside every hold and its release window | whole run | [claude] |
| Minimum rate | Baseline per bin | at least 1 (10 packets/s) | [claude] |
| Release test | Window total minus 4 x baseline, against bins silent x baseline | at least 0.7 | [claude] |
| Repeat | Consecutive holds, start to start | 3 holds, gaps 40..=60 bins, gaps within 10 bins of each other | [claude] |

The rule uses no address, packet size or absolute rate beyond the floor, because
re-dealing changes those (`worlds/practice/README.md:15-20`). It is scoped to
S2 because the map never changes, as claims C14, C16 and C17 were scoped to one
switch [claude].

Real-network analogue: per-port packet counters polled at sub-second intervals,
as streaming telemetry does at a customer edge, looking for gaps followed by
catch-up bursts.

### How bin boundaries are handled

Boundaries still split packets. The two tests are built so the split does not
decide the answer.

- **Silence:** a 1.1 s hold contains at least 10 whole 100 ms bins at any
  offset, and the rule needs 8. Boundaries only affect the partial bins at each
  end.
- **Release:** the test sums a window, so packets moving between bins inside it
  change nothing. Only packets pushed past the window's end count against it.
  At load 1.5, run 3's excess is 62 to 67 packets against 43 required.

A 300 ms window was not enough. It missed every hold ending 90 ms into a bin:
one packet lands in the bin's last 10 ms and opens the window a bin early, so
the bins read 1, 10, 46, 22 and the last 22 packets fall outside. A 400 ms
window removes those misses.

### Evidence so far

Offline Python only, using the same rule with a whole-run baseline.

| Test | 300 ms window | 400 ms window |
|---|---|---|
| Run 3's cycle, 4,800 replays (see Task 1) | 0 misses | 0 misses |
| Modelled 1.1 s hold, 500 start phases | 478 pass | 500 pass |
| Modelled hold of 900 ms or longer, 500 phases each | 477 or 478 pass | 500 pass |
| Modelled hold of 750 ms or less, 500 phases each | 0 pass | 0 pass |
| Modelled 1.1 s pause with no release, 500 phases | 0 pass | 0 pass |

Holds of 800 and 850 ms depend on phase (99 and 349 of 500 pass). That matters
only if hidden runs use holds shorter than run 3's 1.1 s.

### Risks

- It may not be an egg. `submissions/egg-hunt-nov6/CANDIDATES.md` puts this
  candidate at 70%.
- A lag switch on a different S2 customer also reads YES.
- The 40..=60 bin gap bound comes from one deal of a 5 s cycle. If hidden runs
  deal a different period, the rule misses. Dropping the bound would catch that
  at some cost in false positives. Decide before packaging.
- The kit cannot hold and release traffic. Local worlds approximate it with a
  `pause` plant and a short `side_flow`, so they test the rule against our model
  of the behaviour, not the egg itself.
- The claim costs one of the 12 remaining.

## File Structure

| Path | Responsibility |
|---|---|
| `examples/lag_switch/Cargo.toml`, `Cargo.lock` | Copied from `examples/echo`, renamed |
| `examples/lag_switch/src/lib.rs` | Top-of-file design notes and build wiring |
| `examples/lag_switch/src/rule.rs` | The rule on one port's bins |
| `examples/lag_switch/src/fixtures.rs` | Test-only series builders and run 3's cycle |
| `examples/lag_switch/src/replay.rs` | Test-only boundary replays |
| `examples/lag_switch/src/record.rs` | The log record |
| `examples/lag_switch/src/detect.rs` | Log to per-port series to verdict |
| `examples/lag_switch/src/program.rs` | TinyVM UDP counter |
| `examples/lag_switch/src/wire_to_vm.rs` | Test-only VM conversion, from echo |
| `examples/lag_switch/src/switch.rs` | The 100 ms controller |
| `examples/lag_switch/src/bin/audit.rs` | Independent ledger from the full trace |
| `scripts/make-lag-switch-worlds.py` | Generates `worlds/lag-switch/` |
| `scripts/test_make_lag_switch_worlds.py` | Tests the plant schedule |
| `Makefile` | `logger-`, `detector-`, `check-lag-switch`, appended at the end |
| `runs/submit/claim-lag-switch/` | Packaged claim, Task 6 only |

## Global Constraints

- Local egg number 36. Branch `det/egg36-lag-switch`.
- Team log cap 24,576 B. Timer and action I/O at most 4,096 B. Fuel 4,000,000
  per call. Export 16,000 B/s.
- A claim must be right on all 10 hidden runs on the 3x5 grid.
- Follow TDD, with descriptive test names localized to the code they test.
- Small single-purpose files. No block comments except at the top of a file.
- Never fail silently. Missing data reads as unknown, never as zero.
- Commits follow Conventional Commits: one summary sentence, then headings and
  bullets, wrapped at 72 columns. Stage explicit paths, never `-A` or `.`.
- Tag design choices [user] or [claude] in `lib.rs`.
- Makefile edits are additive and at the end.
- Don't touch `docs/LIMITS.md`, the uncommitted `submissions/egg-hunt-nov6/*`
  files or the uncommitted run 3 dashboard files.

## Review Focus

1. A controller timer that is late or missing during a silence should read
   unknown, so no hold is inferred from missing data. Tests: Task 1
   `a_missing_bin_inside_a_silence_splits_it`, Task 4
   `a_missed_tick_marks_its_bins_and_the_next_bin_unknown`.
2. A customer that starts late or is first logged partway should have unknown
   earlier bins, not silence. Test: Task 2
   `a_port_first_logged_late_is_unknown_before_that`.
3. A hold crossing a 1 s record boundary should be one hold. Test: Task 2
   `a_hold_spanning_two_records_is_one_hold`.
4. A flood that saturates the bin counter should not read as unknown, silence
   or catch-up. Tests: Task 1 `a_flood_saturating_every_bin_is_not_a_catch_up`,
   Task 4 `a_bin_count_clamps_below_the_unknown_marker`.
5. A counter that goes backwards, as after a restart, should read unknown. Test:
   Task 4 `a_backwards_counter_reads_unknown_not_silence`.

---

### Task 1: The rule on one port's bins

**Files:**
- Create: `examples/lag_switch/Cargo.toml`, `Cargo.lock` (copy from
  `examples/echo`, set `name = "lag_switch"`)
- Create: `examples/lag_switch/src/lib.rs` (`pub mod rule;` and the two
  `#[cfg(test)]` modules for now)
- Create: `examples/lag_switch/src/rule.rs`, `src/fixtures.rs`, `src/replay.rs`

**Interfaces:**
- Produces:
  - `rule::UNKNOWN: u8 = 255`
  - `rule::{MIN_SILENT_BINS = 8, RELEASE_BINS = 4, MIN_HOLDS = 3, MIN_GAP_BINS = 40, MAX_GAP_BINS = 60, MAX_GAP_SPREAD_BINS = 10}`, all `usize`
  - `rule::Hold { pub start: usize, pub end: usize }` with `Debug, PartialEq`, silent bins `start..end`
  - `rule::holds(bins: &[u8]) -> Vec<Hold>`
  - `rule::is_lag_switch(bins: &[u8]) -> bool`
  - `fixtures::{CATCH_UP, cycle, run}`

- [ ] **Step 1: Write the fixtures**

In `src/fixtures.rs` (declared `#[cfg(test)]` in `lib.rs`):

- `CATCH_UP: &[u8] = &[9, 64]`
- `cycle(len: usize, silent: usize, release: &[u8]) -> Vec<u8>`: `silent` zeros,
  then `release`, then 5s up to `len` bins.
- `run(cycles: &[Vec<u8>]) -> Vec<u8>`: 20 bins of 5, the cycles, 20 bins of 5.
- Run 3's cycle, from `runs/submit/run3/print.txt` bins 100..150:

```rust
pub const RUN3_LO: [u8; 50] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 64, 6, 5, 6, 6, 5, 6, 6, 5, 6, 5, 6, 6, 5, 6, 6, 5, 6, 5, 6, 6, 5, 6, 6, 5, 6, 5, 6, 6, 5, 6, 6, 5, 6, 5, 6, 6, 5];
// RUN3_HI is RUN3_LO with bin 12 set to 69.
```

- [ ] **Step 2: Write the failing rule tests in `rule.rs`**

Each row is one `#[test]`. `c(n)` stands for `cycle(50, n, CATCH_UP)`, and
`[x; k]` for `vec![x; k]` passed to `run`.

| Test | Series | Assertion |
|---|---|---|
| `three_evenly_spaced_holds_with_catch_up_are_a_lag_switch` | `run([c(11); 3])` | true |
| `two_holds_are_not_enough` | `run([c(11); 2])` | false |
| `seven_silent_bins_are_not_a_hold` | `run([cycle(50, 7, &[5, 5, 5, 30]); 3])` | false |
| `eight_silent_bins_are_a_hold` | `run([c(8); 3])` | true |
| `a_release_at_seven_tenths_of_the_held_packets_passes` | `run([cycle(50, 11, &[5, 5, 5, 44]); 3])` | true |
| `a_release_just_below_seven_tenths_does_not` | `run([cycle(50, 11, &[5, 5, 5, 43]); 3])` | false |
| `a_silence_with_no_release_is_not_a_hold` | `run([cycle(50, 11, &[]); 3])` | false |
| `on_off_traffic_has_no_excess_over_its_baseline` | `run` of 5 cycles of 40 zeros then 10 bins of 50 | false |
| `gaps_too_short_are_not_the_cycle` | `run([cycle(30, 11, CATCH_UP); 4])` | false |
| `gaps_too_long_are_not_the_cycle` | `run([cycle(70, 11, CATCH_UP); 4])` | false |
| `gaps_within_ten_bins_of_each_other_are_even` | cycles of length 45, 55, 50 | true |
| `gaps_twenty_bins_apart_are_not_even` | cycles of length 40, 60, 50 | false |
| `a_stray_hold_does_not_hide_three_regular_ones` | cycles of length 15, 50, 50, 50 | true |
| `a_missing_bin_inside_a_silence_splits_it` | `c(11)` with bin 5 = `UNKNOWN`, 3 cycles | false |
| `an_unknown_bin_in_the_release_window_rejects_the_hold` | `c(11)` with bin 12 = `UNKNOWN`, 3 cycles | false |
| `an_unknown_bin_before_a_silence_rejects_the_hold` | `c(11)` with bin 49 = `UNKNOWN`, 3 cycles | false |
| `unknown_busy_bins_stay_out_of_the_baseline` | `c(11)` with bins 30, 31 = `UNKNOWN`, 3 cycles | true |
| `a_silence_at_the_start_is_not_a_hold` | `[c(11); 3].concat()`, no `run` padding | false |
| `a_silence_running_off_the_end_is_not_a_hold` | 20 bins of 5, `[c(11); 2]`, 11 zeros | false |
| `a_port_under_ten_packets_a_second_is_not_judged` | busy bins alternate 1 and 0, 11 zeros, `[30, 1, 0, 1]`, 3 cycles | false |
| `a_port_at_ten_packets_a_second_is_judged` | `run([c(11); 3])` with every 5 replaced by 1 | true |
| `a_flood_saturating_every_bin_is_not_a_catch_up` | `run([cycle(50, 11, &[254; 4]); 3])` with every 5 replaced by 254 | false |

```rust
#[test]
fn holds_reports_the_silent_span_of_each_accepted_hold() {
    let bins = run(&vec![cycle(50, 11, CATCH_UP); 2]);
    assert_eq!(holds(&bins), vec![Hold { start: 20, end: 31 }, Hold { start: 70, end: 81 }]);
}
```

- [ ] **Step 3: Run the tests and see them fail**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib rule::`
Expected: compile error, `is_lag_switch` not found.

- [ ] **Step 4: Implement `holds` and `is_lag_switch` in `rule.rs`**

```text
1. Candidates: every maximal run of bins equal to 0, length >= MIN_SILENT_BINS.
2. Baseline over bins that are not UNKNOWN and not in a candidate or the
   RELEASE_BINS bins after it: busy_sum, busy_bins.
   busy_bins == 0 or busy_sum < busy_bins: no holds.
3. Candidate start..end is a hold when bin start-1 exists and is known, the
   RELEASE_BINS bins from end exist and are known, and, in i64,
   10 * (release_sum * busy_bins - RELEASE_BINS * busy_sum)
       >= 7 * (end - start) * busy_sum.
4. is_lag_switch: some MIN_HOLDS consecutive holds have start-to-start gaps
   each in MIN_GAP_BINS..=MAX_GAP_BINS and within MAX_GAP_SPREAD_BINS of
   each other.
```

- [ ] **Step 5: Run the tests and see them pass**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib rule::`
Expected: all pass.

- [ ] **Step 6: Write the boundary replay tests in `replay.rs`**

Port of the offline evidence. Times are `f64` milliseconds. `rebin` maps a
time to bin `floor((t - shift) / 100)` and keeps bins `0..390`.

`run3_cycle_passes_at_every_offset_load_start_and_placement` loops over:
- `RUN3_LO` and `RUN3_HI`.
- Scales 1, 1.25/1.5 and 1/1.5, carrying the fraction between bins
  (`acc += v * scale; n = floor(acc); acc -= n`).
- Start 0, 7, 14 and 20 s: that many seconds of filler bins (5 at scale 1, else
  `max(1, round(5.6 * scale))`), then the cycle repeated, cut to 400 bins.
- Placement of the `c` packets inside bin `k`, as a fraction for packet `p`:
  `even` `(p + .5) / c`, `start` `.001 * (p + 1)`, `end` `1 - .001 * (p + 1)`.
  `spread` uses `start` after an empty bin, otherwise `end` when `c > 30`,
  otherwise `even`.
- Shift `s - 500` for `s` in `0, 10, ..., 490`.

Assert 4,800 trials and `is_lag_switch` true for all of them.

`modelled_hold(hold_ms, phase_ms, release) -> Vec<f64>` sends every `1000 / 56`
ms up to 39,000 ms. A packet with `t >= phase` and `p = (t - phase) % 5000 < hold`
moves to `phase + floor((t - phase) / 5000) * 5000 + hold + 100 + 150 * p / hold`,
or is dropped when `release` is false.

| Test | Hold ms | Phases 100, 110, ..., 5090 | Assertion |
|---|---|---|---|
| `a_modelled_hold_of_900_ms_or_more_passes_at_every_phase` | 900, 1000, 1100, 1500 | shift 0 | all 500 pass, each |
| `a_modelled_hold_of_750_ms_or_less_never_passes` | 500, 700, 750 | shift 0 | none pass |
| `a_modelled_pause_with_no_release_never_passes` | 1100, `release` false | shift 0 | none pass |

- [ ] **Step 7: Run the replays and see them pass**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib replay::`
Expected: all pass. A failure here means the Rust rule differs from the
evidence. Stop and report it rather than adjusting the thresholds.

- [ ] **Step 8: Commit**

```bash
git add examples/lag_switch/Cargo.toml examples/lag_switch/Cargo.lock examples/lag_switch/src/lib.rs examples/lag_switch/src/rule.rs examples/lag_switch/src/fixtures.rs examples/lag_switch/src/replay.rs
git commit -m "feat(lag-switch): Add the hold-and-release rule on per-port bins"
```

### Task 2: The log record and the detector

**Files:**
- Create: `examples/lag_switch/src/record.rs`, `src/detect.rs`
- Modify: `examples/lag_switch/src/lib.rs` (add the modules and, under
  `not(feature = "switch")`, `detect_program!(detect::detect)`)

**Interfaces:**
- Consumes: `rule::{UNKNOWN, is_lag_switch}`
- Produces:
  - `record::{TAG: u8 = 0xf5, PORTS: usize = 32, BINS_PER_RECORD: usize = 10}`
  - `record::PortBins { pub port: u8, pub bins: [u8; BINS_PER_RECORD] }`
  - `record::Record { pub start_bin: u16, pub ports: Vec<PortBins> }`
  - `record::{encode(&Record) -> Vec<u8>, decode(&[u8]) -> Vec<Record>}`
  - `detect::detect(log: &[u8]) -> bool`

Layout: `[TAG, start_bin u16 LE, n, n x (port - 100, 10 x count u8)]`, so a
record is `4 + 11n` bytes. `decode` keeps every whole record up to the first
that is cut short or malformed, as echo's does.

- [ ] **Step 1: Write the failing tests**

`record.rs`, modelled on `examples/echo/src/record.rs`:
- `records_round_trip_in_order`
- `an_empty_log_has_no_records`
- `a_log_cut_mid_record_keeps_every_whole_record_before_the_cut`
- `a_foreign_tag_ends_the_parse`
- `malformed_rows_end_the_parse`: covers `port >= 32`, ports not strictly
  increasing, `start_bin % 10 != 0` and `n > 32`.

`detect.rs`, with `log(&[(port, series)])` cutting each series into 10-bin
records and `lag()` being 20 bins of 5, 3 cycles of `cycle(50, 11, CATCH_UP)`
and 30 bins of 5 (200 bins, holds at 20, 70 and 120):

| Test | Log | Assertion |
|---|---|---|
| `a_port_with_three_holds_is_the_egg` | port 3 `lag()` | true |
| `a_steady_port_is_not` | port 3 `vec![5; 200]` | false |
| `a_steady_neighbour_does_not_mask_the_lag_port` | port 0 steady, port 3 `lag()` | true |
| `two_ports_holding_in_turn_do_not_add_up` | port 0 holds at 20 and 120, port 3 holds at 70 | false |
| `a_hold_spanning_two_records_is_one_hold` | `lag()`, whose hold at 20 crosses bin 30 | true |
| `a_missing_record_over_a_hold_reads_unknown_not_silence` | `lag()` without the record at bin 70 | false |
| `a_missing_record_over_busy_bins_changes_nothing` | `lag()` without the record at bin 160 | true |
| `a_port_first_logged_late_is_unknown_before_that` | port absent from records before bin 100 of a series with holds at 120, 170, 220 | true |
| `a_repeated_start_bin_keeps_the_first_record` | a `lag()` log, then a steady record for bin 70 | true |
| `records_out_of_order_are_sorted` | `lag()` records reversed | true |
| `empty_cut_and_foreign_logs_are_false` | empty, first tenth of a `lag()` log, first byte changed | false |

- [ ] **Step 2: Run the tests and see them fail**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib --no-default-features`
Expected: compile error, `detect` not found.

- [ ] **Step 3: Implement `encode`, `decode` and `detect`**

`detect` builds one series per port, sized to the last logged bin, filled with
`UNKNOWN`. Each record fills its bins, and the first record written for a
`start_bin` wins. The verdict is `is_lag_switch` on any port.

- [ ] **Step 4: Run the tests and see them pass**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib --no-default-features`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add examples/lag_switch/src/lib.rs examples/lag_switch/src/record.rs examples/lag_switch/src/detect.rs
git commit -m "feat(lag-switch): Add the log record and the detector"
```

### Task 3: The data-plane counter

**Files:**
- Create: `examples/lag_switch/src/program.rs`, `src/wire_to_vm.rs` (copy echo's,
  keep only the fields and instructions used)
- Modify: `examples/lag_switch/src/lib.rs` (`#[cfg(feature = "switch")] pub mod program;`)

**Interfaces:**
- Consumes: `record::PORTS`
- Produces: `program::{COUNTER_ID: u32 = 1, COUNTER_SLOTS: usize = PORTS, PROGRAM: &str}`

Follow the `Pipeline` test harness in `examples/echo/src/program.rs`.

- [ ] **Step 1: Write the failing tests**

- `counts_udp_data_from_each_host_port`: UDP (`ip_proto` 17), `kind` 0, ports
  100 and 131. Assert counter slots 0 and 31 each read 1.
- `ignores_tcp_and_other_kinds`: TCP data and UDP `kind` 4. Assert all slots 0.
- `ignores_switch_ports_and_ports_past_the_tracked_range`: ports 2 and 132.
  Assert all slots 0.

- [ ] **Step 2: Run the tests and see them fail**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib program::`
Expected: compile error, `PROGRAM` not found.

- [ ] **Step 3: Write `PROGRAM`**

One stage with `mem=1` and `alu` sized to the checks: when `kind == 0`, `ip_proto == 17` and
`ingress_port - 100 < 32` (unsigned), add 1 to `c1[port - 100]`.

- [ ] **Step 4: Run the tests and see them pass**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib program::`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add examples/lag_switch/src/lib.rs examples/lag_switch/src/program.rs examples/lag_switch/src/wire_to_vm.rs
git commit -m "feat(lag-switch): Count UDP data per host port in the data plane"
```

### Task 4: The 100 ms controller

**Files:**
- Create: `examples/lag_switch/src/switch.rs`
- Modify: `examples/lag_switch/src/lib.rs` (`switch_program!(switch::Logger)`, and
  the full top-of-file notes: the rule, the [claude] choices, the record, the
  analogue)

**Interfaces:**
- Consumes: `program::{COUNTER_ID, COUNTER_SLOTS, PROGRAM}`,
  `record::{Record, PortBins, encode, PORTS, BINS_PER_RECORD}`, `rule::UNKNOWN`
- Produces:
  - `switch::{LOGGER: u32 = 2, BIN_NS: u64 = 100_000_000}`
  - `switch::next_tick_delay(now_ns: u64) -> u64`
  - `switch::bin_counts(previous: &[u64], current: &[u64]) -> [u8; PORTS]`
  - `switch::Logger`, implementing `SwitchProgram`

Tick `k = now_ns / BIN_NS`, and its reading covers bin `k - 1`. Keep every bin
for the run, count how many records have gone out, and emit each whole record
of 10 bins as soon as it is complete. Include only ports whose counter has ever
been non-zero. Only S2 installs the program and runs timers. Other switches
return an empty setup and no actions.

- [ ] **Step 1: Write the failing tests**

- `only_s2_installs_the_counter_and_schedules_ticks`
- `the_first_timer_names_s2_the_logging_switch_and_logs_nothing`
- `each_tick_realigns_to_the_next_100_ms_boundary`:
  `next_tick_delay(0) == BIN_NS`, `next_tick_delay(102_000_000) == 98_000_000`.
- `a_bin_count_clamps_below_the_unknown_marker`: a delta of 300 reads 254.
- `a_backwards_counter_reads_unknown_not_silence`
- `a_missing_or_short_counter_array_reads_unknown_for_that_bin_and_the_next`
- `a_record_goes_out_every_ten_bins_with_only_ports_seen_so_far`: ticks 1 to 10
  with port 3 rising by 6 log exactly
  `Record { start_bin: 0, ports: vec![PortBins { port: 3, bins: [6; 10] }] }`.
- `a_missed_tick_marks_its_bins_and_the_next_bin_unknown`: ticks 1, 2, 5, ... give
  bins `[6, 6, UNKNOWN, UNKNOWN, UNKNOWN, ...]`.
- `a_second_timer_in_the_same_bin_adds_no_bin`
- `the_worst_timer_fits_the_4096_byte_abi`: 32 ports at maximum counters, as in
  echo's ABI test.
- `a_full_run_with_every_port_stays_under_the_log_cap`:
  `40 * (4 + 32 * 11) = 14_240 <= 24_576`, from real encoded records.

- [ ] **Step 2: Run the tests and see them fail**

Run: `cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib switch::`
Expected: compile error, `Logger` not found.

- [ ] **Step 3: Implement the functions and `Logger`**

- [ ] **Step 4: Run every test and both wasm builds**

Run:
```bash
cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib
cargo test --offline --manifest-path examples/lag_switch/Cargo.toml --lib --no-default-features
cargo build --offline --release --manifest-path examples/lag_switch/Cargo.toml --target wasm32-unknown-unknown --target-dir examples/lag_switch/target/switch
cargo build --offline --release --manifest-path examples/lag_switch/Cargo.toml --target wasm32-unknown-unknown --no-default-features --target-dir examples/lag_switch/target/detect
```
Expected: all pass, and both builds finish.

- [ ] **Step 5: Commit**

```bash
git add examples/lag_switch/src/lib.rs examples/lag_switch/src/switch.rs
git commit -m "feat(lag-switch): Log each S2 port's 100 ms bins once a second"
```

### Task 5: Test worlds, audit and the make target

**Files:**
- Create: `scripts/make-lag-switch-worlds.py`, `scripts/test_make_lag_switch_worlds.py`
- Create: `examples/lag_switch/src/bin/audit.rs`
- Generate: `worlds/lag-switch/` (`run*.toml`, `answers.toml`, `README.md`)
- Modify: `Makefile` (append only), `examples/lag_switch/Cargo.toml` already holds the `audit` bin

**Interfaces:**
- Consumes: `app`, `plant`, `base`, `BACKGROUND`, `LOADS` from
  `scripts/make-traceroute-worlds.py`, imported as `scripts/make-echo-worlds.py`
  does; `record::{decode, encode, PORTS}`; `detect::detect`
- Produces: `hold_plants(starts_ms, hold_ms=1100, release_share=1.0, rate_pps=37.5) -> str`

The player is app 170 at S2, prefix `10.170.0.0/24`, host 9, `preset = "fortnite"`,
`size_bytes = 200`, `rate_mbps = 0.06` (37.5 packets/s at load 1.0 and 56.25 at
1.5, matching run 3). Its peer is app 171 at S4, prefix `10.171.0.0/24`, host 1.
`side_flow` is scaled by load like the player, so the burst keeps its proportion
at every load.

- [ ] **Step 1: Write the failing plant test**

`test_hold_plants_pause_then_release_the_held_packets`: for
`hold_plants([3000], hold_ms=1100, release_share=1.0, rate_pps=37.5)`, assert
one `pause` with `at_ms = 3000`, `for_ms = 1100`, and one `side_flow` with
`start_ms = 4200`, `stop_ms = 4350`, `rate_pps = 275`, `proto = "udp"`,
`size_bytes = 200`.

`test_a_zero_release_share_emits_only_pauses`.

- [ ] **Step 2: Run the test and see it fail**

Run: `python3 -m unittest discover -s scripts -p 'test_make_lag_switch_*.py'`
Expected: fails, the script does not exist.

- [ ] **Step 3: Write the generator**

Burst rate is `round(rate_pps * hold_ms * release_share / 150)`, starting 100 ms
after the hold ends and lasting 150 ms. Unless noted, starts are every 5 s from
the first hold, 7 holds. Each world runs at loads 1.0, 1.25 and 1.5.

| World | On | What |
|---|---|---|
| run01 | yes | grid, first hold 3000 ms |
| run02 | yes | grid, first hold 3030 ms |
| run03 | yes | grid, first hold 3050 ms |
| run04 | yes | grid, first hold 3090 ms, the case a 300 ms window missed |
| run05 | yes | grid, first hold 7000 ms, 6 holds |
| run06 | yes | grid, 900 ms holds |
| run07 | yes | grid, 1500 ms holds |
| run08 | yes | grid, player at 0.12 Mbit/s, `rate_pps = 75` |
| run09 | yes | grid, player at 0.02 Mbit/s, `rate_pps = 12.5`, the slowest judged |
| run10 | yes | truth-like, first hold 3000 ms |
| run11 | yes | truth-like, first hold 3090 ms |
| run12 | no | grid, steady player |
| run13 | no | grid, pause with no release (`release_share = 0`) |
| run14 | no | grid, release of 40% of the held packets |
| run15 | no | grid, 600 ms holds with full release |
| run16 | no | grid, two holds only |
| run17 | no | grid, holds at 3, 6, 15, 19 and 28 s |
| run18 | no | grid, steady player, 1-2 down 10-15 s and 2-3 down 22-27 s |
| run19 | no | truth-like as it is |
| run20 | no | grid, S2 customer `preset = "amazon"`, `proto = "udp"`, `on_ms = 3900`, `off_ms = 1100` |
| run21 | no | grid, the same customer with `on_ms = 1000`, `off_ms = 4000` |

Truth-like worlds start from `worlds/truth-like/run1.toml`, as echo's
`truth_like` does, with log cap 24,576 B and the player added.

- [ ] **Step 4: Run the tests and generate the worlds**

Run:
```bash
python3 -m unittest discover -s scripts -p 'test_make_lag_switch_*.py'
python3 scripts/make-lag-switch-worlds.py
```
Expected: tests pass, and it prints `wrote 21 worlds, 63 runs`.

- [ ] **Step 5: Write `audit.rs`**

Same shape as `examples/echo/src/bin/audit.rs`. Rebuild each S2 host port's UDP
data ingress times from `PacketIngress`. Panic on any log write from another
switch or any refused write. Assert two things:

- Each record's 10-bin total equals the ledger between consecutive log writes,
  skipping records with an `UNKNOWN` bin.
- Each known bin `k` lies between the ledger's count over the window narrowed
  by 5 ms at each end and over the window widened by 5 ms.

Print a `PASS` line with record count, log bytes and `detect`.

- [ ] **Step 6: Append the make target**

At the end of `Makefile`, copy the echo block as `LAG_SWITCH_DIR`,
`LAG_SWITCH_SWITCH`, `LAG_SWITCH_DETECT`, `logger-lag-switch`,
`detector-lag-switch` and `check-lag-switch`. Audit `run04` and `run13` at load
1.5. Finish with:

`python3 scripts/practice-check.py --worlds worlds/lag-switch --switch $(LAG_SWITCH_SWITCH) --detect $(LAG_SWITCH_DETECT) --egg 36`

- [ ] **Step 7: Run it**

Run: `make check-lag-switch`
Expected: exit 0, 63/63 labeled runs correct, 2/2 audits pass. A wrong world
means a rule or model problem. Report it instead of editing the label.

- [ ] **Step 8: Record the margins**

Add a `MEASURED` block to the generator, as echo's has: the on-world holds
accepted, the off-world closest release ratio and the largest team log. Regenerate.

- [ ] **Step 9: Commit**

```bash
git add scripts/make-lag-switch-worlds.py scripts/test_make_lag_switch_worlds.py examples/lag_switch/src/bin/audit.rs worlds/lag-switch Makefile
git commit -m "test(lag-switch): Add hold-and-release worlds and a trace audit"
```

### Task 6: Package the claim (only when asked)

This spends one of the 12 remaining claims once sent, so run it only on request.

**Files:**
- Create: `runs/submit/claim-lag-switch/{switch.wasm, detect.wasm, SHA256SUMS, COMMIT, README.md, RESULTS.txt}`

**Interfaces:**
- Consumes: the wasm built by `make check-lag-switch`

- [ ] **Step 1: Decide the 40..=60 bin gap bound** (see Risks)

- [ ] **Step 2: Run the crash check and the rebuild check**

Run `make check-lag-switch`, then the three practice truth worlds moved onto the
grid at loads 1.0, 1.25 and 1.5, then a clean rebuild from `COMMIT` in a fresh
target directory.
Expected: exit 0 everywhere, empty stderr, byte-identical wasm.

- [ ] **Step 3: Write the package**

Follow `runs/submit/claim-echo/README.md` and `RESULTS.txt`. Include the Limits:
the unconfirmed egg, the local labels, the gap bound and the kit's approximation
of hold-and-release.

- [ ] **Step 4: Commit**

```bash
git add runs/submit/claim-lag-switch
git commit -m "chore(submit): Package the egg 36 claim"
```
