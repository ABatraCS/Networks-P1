# A4 log and replay analysis plan

Plan disposition: [consolidated retired plans](../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Plan for turning each round's downloads into business and switch decisions. Design: [log-design.md](../../a4-notes/log-design.md).
Written 2026-11-10. Website actions stay manual (R34); every step is local except downloads and uploads.

## Questions the analysis must answer

| Decision | Question | Sources |
|---|---|---|
| Peering | Which ASes would save the most Tier-1 fee if we peered? | Replay border crossings, prefix-to-AS map |
| Transit / backup | Is a seller forwarding what we pay for, on time? | Replay, statements `paid_to`, meters |
| Pricing / renewals | Per neighbour: Mb each way by class, settlement in/out, net value | Replay, meters, statements |
| Hardware | Which links run full or drop, and when? | Replay egress and drops |
| Queues | Which class misses its deadline, and at which port? | Replay timing vs class deadlines |
| Exits | Does a different exit or path make Calls/Trading on time? | Replay per-exit latency, statements `on_time_mb`, `q` |
| Failover | Detection lag and false alarms vs the failure list | Replay `LinkDeclared`, failure list, diary |

Motivating local example: full-ring Tier-1 run, AS 1 delivered 7.5 of 29.5 Mb Calls on time ($35/Mb), Jane Street q = 0, and a $2,214 Tier-1 fee against $2,220 value.

## Steps

1. **Gate: real downloads.** Get one world's Round 1 replay, log, statements, meters and failures; confirm `simlog_dump` decodes the replay.
2. **Replay analyzer (Rust bin, TDD).** Tests use small local replays with known traffic; output CSV per table below.
3. **Border ledger.** Per neighbour AS, direction, class and second: bytes. Check it against meter readings to validate the analyzer.
4. **Tier-1 cost map.** Tier-1 Mb and fee by remote AS (source and destination); ranks peering targets.
5. **Link view.** Per port and second: utilization, latency percentiles, drops by queue and reason.
6. **Deadline view.** Per class and exit: delivery delay distribution and on-time fraction; join with statement `q` and `on_time_mb`.
7. **Failover view.** Each true failure: when we declared it, when routes changed, packets lost meanwhile.
8. **Full inventory.** Every sender-to-receiver pair crossing our borders with throughput over time; flag pairs no rule above explains.
9. **Diary in the switch.** `diary.rs`: encoder unit tests, byte-volume check in a practice run, then the website dry run.
10. **Round report.** One markdown summary per round: per-neighbour business table and per-port switch table, with recommended changes.

## Status

- 2026-11-10: steps 2-4 in [tools/a4_replay](../../tools/a4_replay/README.md). Ledger bins are 5 s meter epochs, not seconds.
  Validated on a local practice replay against statement `tier1_mb`; the meter check waits on step 1.
- 2026-11-10: step 9 local parts done. Diary in the switch, `a4_diary` decoder and failover join (step 7's detection half).
  Practice run, 30 s, 5 failures: 116-150 B per switch, no counts, no `full`. Website dry run pending: [diary-dry-run.md](diary-dry-run.md).
- 2026-11-10: first website dry run: bytes ≥ 0x80 were lost and CR escaped. Diary format 2 keeps bytes 7-bit and adds queue drops,
  injection usage and route changes: 298-482 B per switch in the same run. Probe and normal dry runs pending: [diary-dry-run.md](diary-dry-run.md).

## Order and stopping points

- Steps 1-4 first: they feed agreement decisions, which have the longest lead time (cutoffs, partner replies).
- Steps 5-7 next, for switch changes; step 9 can run in parallel since it only adds controller state.
- Each step lands in its own commit with tests; any recommendation names its evidence (round, world, table).
