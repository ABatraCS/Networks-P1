# Amazon bot: independent constant-host worlds

These local worlds were designed from the assignment handout, the supplied requirement
“Amazon bot: constant traffic”, raw truth logs/customers, and public simulator source.
No detector implementation, prior Amazon analysis, existing claim suite, or detector
threshold was consulted. They are hypothesis tests, not recovered hidden server worlds.

## Evidence and behavioral interpretation

Raw `runs/submit/run2/team.log` decodes completely (50,490 / 50,490 bytes), using
`scripts/stress-check.py` only for record decoding and held-counter reconstruction.
The customers file maps `10.29.156.0/24` to Amazon shoppers and the nested
`10.29.156.200/32` to Amazon Prime member. Both originate at switch 7.
The ordinary shoppers send 1000-byte TCP packets, about 159 per second, in the
intervals 0–8, 16–24, and 32–40 seconds. The Prime member sends 200-byte TCP
packets in every recorded second 0–38: 46 in second 0 and 47 in each later
second. Another Amazon range, `10.34.207.0/24`, sends 1000-byte bursts offset
by 4 seconds, about 120 packets/s, without an exposed steady member.
One-packet boundary spill occurs just before some shopper restart seconds.
These are source/offered counters, not evidence of end-to-end delivery.
Run1 fully decodes (64,509 / 64,509 bytes), but its 15-entry dictionary omits
Amazon; it cannot independently confirm host behavior for Amazon.

The tested hypothesis is **an individually continuous small TCP sender within
an address block independently identified as Amazon by recurring shopper bursts**.
A matching source switch alone is insufficient; summing multiple intermittent
hosts is insufficient. IPs, host suffixes, switch numbers, app order, seeds, and
rates are not fixed identifiers. The truth data does not reveal hidden timing,
size, rate, or protocol tolerances. Cases that require guessing those tolerances
are explicitly separated below. Even the core labels are local interpretations,
not a guarantee of the hidden egg's precise definition.

## Public simulator modeling limits

The public simulator rejects overlapping app prefixes and rejects `/32` apps
because they have zero usable host capacity. This was verified against the
provided release binary. Therefore each Amazon /24 is represented by disjoint
app allocations: shoppers use `.0/26`, and a candidate uses a `/30` at `.192`,
`.200`, `.208`, `.216`, `.224`, `.232`, `.240`, or `.248`. The candidate address
is the first usable host of that allocation. Thus shared /24 membership is
preserved, while the exact truth-run `/24` plus nested `/32` customer contract
is **not** reproduced. A detector must not assume that each synthetic contract
row itself is a customer /24. This distinction is visible in every TOML.

All cases use the published 15-switch, 22-link grid, 40 seconds, 10 Mbps links,
500 us link latency, 40,000-byte queues, 80 controller events/s, 16,000 export
bytes/s, and a 24,576-byte claim log cap. Each has two Amazon shopper groups,
Netflix, bidirectional Fortnite, Jane Street, a separate burst transfer, Ping,
and unrelated constant small TCP. IP blocks, placement, and app row order are
seeded independently for each case. Base shoppers have four hosts and 8s on /
8s off, with the second group shifted 4s; exact seeds, rates, source blocks,
and candidate settings are recorded in the manifests. Congestion and unrelated
hidden eggs are not reconstructed. Network failures could obscure observations
without changing whether the source generated a continuous stream.

## Reproduction and manifests

Run `python3 scripts/make-amazon-worlds.py` from any directory. Generation is
deterministic and needs only Python. `answers.json` is a JSON array of the
unambiguous local core cases, with boolean `expected` values. Each row includes
name, file, category, rationale, seed, group identity, candidates, and plants.
`exploratory.json` has the ambiguous cases, whose expected values are `null`;
never count these as pass/fail tests until an explicit interpretation is chosen.

For simulator validation without any detector:

```sh
python3 scripts/make-amazon-worlds.py --validate /path/to/competitive_net_sim
```

This runs all 44 worlds (both placement scopes) for all 40 seconds with the built-in forwarding harness
and writes `validation.json` with exit status and the app-summary tail. It
checks simulator acceptance and completion, not classifier accuracy. To obtain
packet-level evidence, run an individual case with `run-world WORLD --log
/tmp/case.simlog` and inspect it with `simlog_dump /tmp/case.simlog --host-traffic`. A supplied logging program
can be tested separately with `--program LOGGER --team-log /tmp/case.team`.
No server upload or claim is performed by this generator.

## Packet-level spot-checks

`semantic-checks.json` records source-ingress data counts from full simulator
traces for four root cases, retaining only packets at least 200 bytes to exclude
ACKs. The reference positive has one host active in all 40 seconds and its four
ordinary shoppers active in only 24 seconds each. The alternating-host near miss
has small hosts active in 24 and 16 seconds, although the /24 aggregate is active
in all 40. The ordinary staggered population is also aggregate-active in all 40,
while every individual host is active in at most 25 seconds. The deliberately
paused candidate is active in only 28 seconds. Bin-boundary spill explains some
one-second differences among hosts in the same shopper population. These checks
verify the intended source behavior independently of any logging program or detector.

## Placement scopes

The root worlds intentionally shuffle source switches as a portability challenge.
The assignment explicitly promises address shuffling and fixes the physical map;
it does not explicitly promise shopper attachment changes. Raw run2 puts both
Amazon groups and the Prime member at S7. Thus randomized placement tests a
stronger generalization requirement than the currently observed truth setup.

The [`s7/`](s7/README.md) directory is a separate deterministic, matched suite:
Amazon-group apps and candidate sender apps move to S7, including the candidate
in the wrong-prefix near miss. Every IP, rate, schedule, peer, unrelated app
placement, and expected label is preserved. The receive-only Amazon app also
moves to S7. Peer apps remain where they originally were. These variants test
the observed attachment scope. They do not replace or relabel the originals.

## Every world

| World | Expected | Exact condition / rationale |
|---|---|---|
| [yes-reference](yes-reference.toml) | YES | A 200-byte TCP host in the shoppers /24 sends continuously at 47 packets/s. |
| [yes-shuffled](yes-shuffled.toml) | YES | Same behavior with independently shuffled IPs, app order, switches, and seed. |
| [yes-slower](yes-slower.toml) | YES | Continuous Amazon host at 30 packets/s; shoppers still have repeated quiet periods. |
| [yes-faster](yes-faster.toml) | YES | Continuous Amazon host at 70 packets/s; no exact truth-run rate assumption. |
| [yes-shifted-shoppers](yes-shifted-shoppers.toml) | YES | Shopper bursts are offset by 3 seconds; the small host continues through every shopper gap. |
| [yes-second-amazon](yes-second-amazon.toml) | YES | The steady host belongs to the second of two Amazon /24s, not the first. |
| [yes-two-bots](yes-two-bots.toml) | YES | Both Amazon /24s contain a continuously sending 200-byte TCP host. |
| [no-ordinary-only](no-ordinary-only.toml) | NO | Only ordinary bursty Amazon traffic; steady Netflix, UDP games, and unrelated small TCP remain. |
| [no-receive-only-host](no-receive-only-host.toml) | NO | A small-prefix host exists inside Amazon but is only a receiver, never a data sender. |
| [no-extra-large-shoppers](no-extra-large-shoppers.toml) | NO | More ordinary 1000-byte shoppers join Amazon with the same on/off schedule. |
| [near-small-bursty](near-small-bursty.toml) | NO | The small TCP host follows 8-second on/off cycles; it is not continuous. |
| [near-small-anti-phase](near-small-anti-phase.toml) | NO | The small host sends only while ordinary shoppers are quiet, then stops during their bursts. |
| [near-wrong-prefix-same-switch](near-wrong-prefix-same-switch.toml) | NO | A continuous small TCP host shares the Amazon source switch but belongs to a different /24. |
| [near-two-alternating-hosts](near-two-alternating-hosts.toml) | NO | Two small hosts alternate 8-second bursts; their combined traffic is constant but neither host is. |
| [near-staggered-ordinary-population](near-staggered-ordinary-population.toml) | NO | Four multi-host ordinary shopper populations alternate 8-second bursts at offsets 0, 4, 8, and 12 seconds; aggregate traffic never stops, but every individual host has repeated gaps. |
| [near-small-long-pause](near-small-long-pause.toml) | NO | The small host has a deliberate 12-second pause in the middle of the run. |
| [explore-udp](explore-udp.toml) | AMBIGUOUS | Continuous Amazon host uses UDP: truth evidence is TCP, but the supplied hypothesis does not specify protocol. |
| [explore-large-packets](explore-large-packets.toml) | AMBIGUOUS | Continuous Amazon host sends 1000-byte TCP: unclear whether the egg requires the observed small-packet fingerprint. |
| [explore-late-start](explore-late-start.toml) | AMBIGUOUS | The small host starts at 15 seconds then stays constant: required duration is unpublished. |
| [explore-same-shopper-host](explore-same-shopper-host.toml) | AMBIGUOUS | A normal shopper host also emits constant small TCP through a side_flow plant; no distinct bot address. |
| [explore-subsecond-gaps](explore-subsecond-gaps.toml) | AMBIGUOUS | Small host alternates 900 ms on / 100 ms off: continuity tolerance is unspecified. |
| [explore-entire-amazon-steady](explore-entire-amazon-steady.toml) | AMBIGUOUS | Every ordinary Amazon shopper sends continuously; no distinct small host or burst fingerprint remains. |
