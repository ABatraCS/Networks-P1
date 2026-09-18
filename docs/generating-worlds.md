# Generating worlds

The kit ships five practice topologies and fifteen failure schedules. They
are generated files, not hand-written: each one records the `seed`,
`family`, and `generator` version it came from. The tool that wrote them is
not in this repo, so this is a replacement for it, not a copy. Same
interface, same file format, different bytes for a given seed.

That last point matters. A seed only identifies a world relative to the
generator that produced it, so worlds from this tool carry
`generator = 100` and up, keeping them distinguishable from the shipped
ones at a glance.

## Two commands

```sh
competitive_net_sim gen-world <out.toml> --family <f> --seed <n> --switches <n>
competitive_net_sim gen-failures <world.toml> <out.toml> --seed <n>
```

A world's name defaults to its filename, and a schedule records the name of
the world it was cut against. Renaming a world file after the fact breaks
that link, so pass `--name` if the two need to differ.

A run takes its length from the schedule whenever one is given, so the
world's own `duration_ms` stops applying. `gen-failures` says so when the
two disagree.

## Families

| Family        | Shape                                    | Diameter at 24 switches |
| ------------- | ---------------------------------------- | ----------------------- |
| `ring_chords` | Hamiltonian cycle plus chords            | 12 with no chords       |
| `grid`        | Near-square row-major mesh               | 8                       |
| `hub_spoke`   | Two hubs, every spoke on both            | 2                       |
| `dumbbell`    | Two rings joined at a narrow waist       | 11                      |
| `dual_hub`    | Two hubs with own spokes, joined twice   | 3                       |
| `core_edge`   | Meshed core, every other switch single-homed | 6                   |
| `thin_waist`  | Two rings joined by exactly one link     | 13                      |

Four of the seven are 2-edge-connected: no single link is a bridge. This is
not cosmetic. `Schedule::validate` refuses a failure that would partition
the world unless the schedule opts in, so a topology with bridges gives an
ordinary failure generator a smaller pool to cut from, and a tree gives it
nothing. Those four build a skeleton and a repair pass covers whatever
bridges are left.

The other three — `dual_hub`, `core_edge`, `thin_waist` — keep their
bridges, because in each case the bridge *is* the shape. They are what a
partitioning schedule is generated against; see [Cutting a bridge on
purpose](#cutting-a-bridge-on-purpose).

Two hubs rather than one in `hub_spoke`, for the same reason: a single hub
makes every spoke link a bridge. The shipped hub worlds are dual-hub too.

## The families with bridges on purpose

Three families keep a link whose loss splits the world. Repairing those
bridges would turn each one into a family that already exists, and the
bridge is the property worth testing.

### `dual_hub`

Two hubs each carry their own spokes, and the hubs are joined by two routes
that share no link: one direct, one through a relay switch. So each hub has
**two ports that both lead to the other hub**.

That is the property being tested. A program that keys its forwarding state
by destination rather than by port has two ports to choose between here, and
has to keep both straight when one of them goes down.

The spokes are single points of failure and stay that way. Repairing those
bridges would attach every spoke to both hubs, which is just `hub_spoke`
again. The consequence is that only the three links between the hubs can
ever be cut by default, which is exactly where an ordinary schedule should
spend its events. Nothing enforces that by hand: a spoke cut would partition
the world, so the generator leaves it alone unless asked with
`--partitions`.

`--extra-links N` adds N more relays, each forming another disjoint route,
so a hub ends up with `N + 2` ports toward the other side. Relays come out
of the same switch budget as the spokes.

This is the closest the world format can get to two parallel links between
one pair of switches. Actual parallel links are rejected by
`World::validate` as a duplicate declaration, so the two-route shape stands
in for them.

### `core_edge`

A ring of `(n / 3).max(3)` core routers with `--extra-links` chords across
it, and every other switch hanging off exactly one core router by a single
link. At 24 switches that is 8 core routers, 8 cuttable core links, and 16
uplinks that are each the only way to reach one switch.

Unlike `hub_spoke`, where a spoke sits on both hubs, an edge switch here has
one uplink and no second way home. Cutting it does not lengthen the path to
that switch — it removes the switch from the network. A program cannot route
around it at all, so what is worth grading is whether it stops black-holing
the pairs it *can* still reach, and how fast it routes to the stranded
switch once the link is back.

`--extra-links N` adds N chords inside the core only. An edge switch never
gets a second uplink; that would undo the one property the family exists
for. At `--extra-links 0` the core is a bare ring, which is still
2-edge-connected — the property the shape needs. The default is roughly one
chord per three core routers, so an unqualified `core_edge` world has a
genuinely meshed core.

### `thin_waist`

Two rings joined by exactly one link. `dumbbell` uses two so the waist
survives losing one; this uses one, on purpose.

The waist is the only bridge in the world, and cutting it separates every
app on the left from every app on the right. That is the largest blast
radius this format can express: at 24 switches, 144 app pairs lose their
path at once, and it is not a reroute at all but a stretch of the run where
half the pairs have nowhere to go.

`--extra-links N` adds N chords inside each ring. Nothing crosses the waist
but the waist — a second crossing link would make this a `dumbbell`. That is
enforced rather than hoped for: chords are scattered within one side, and
`generate` refuses a `thin_waist` world that does not have exactly one
bridge.

## Cutting a bridge on purpose

By default no schedule cuts a link the world cannot survive. `gen-failures
--partitions` changes that:

| Value | Meaning |
| ------ | ------- |
| `forbid` | The default. Every cut leaves the world in one piece. |
| `allow` | Either kind. On a 2-edge-connected world this is `forbid`. |
| `only` | Bridges alone. The only setting that *guarantees* a partition. |

`only` exists because `allow` is not enough where it matters. A
`thin_waist` world has one bridge among twenty-five links, so a pool that
merely permits bridges and picks uniformly would cut the waist in six
events only about a fifth of the time — the family built to be partitioned
would usually never be. On `core_edge`, where the uplinks outnumber the core
links, `allow` already produces a mix.

Asking for `only` on a world with no bridge is an error, not a quiet
downgrade to an ordinary schedule:

```console
$ competitive_net_sim gen-failures hard-grid.toml out.toml --seed 1 --partitions only
Error: world 'hard-grid' is 2-edge-connected, so no single failure could
partition it; drop --partitions only
```

The written schedule carries `allow_partition = true`, and it reflects what
was actually cut rather than what was asked for: a run generated under
`allow` that happened to pick only safe links produces the same file
`forbid` would have, down to the bytes. A schedule that partitions nothing
does not mention the key at all.

`--min-blast-radius` interacts with this. Blast radius counts app pairs
whose shortest-path hop count *changes* when the link dies, and a pair that
loses its path entirely counts too — so a bridge scores very high, and a
high floor becomes a second, indirect way to select partitioning cuts. The
floor's error message says "disturbs" rather than "reroutes" for that
reason: a bridge cut strands pairs instead of moving them.

### What the scorer does about it

Traffic between two apps with no path between them is excluded from the
delivery rate — from both the numerator and the denominator — and from the
per-event recovery time. Without that, every partition run would fail on
physics: at 24 switches a cut waist strands about a quarter of the workload,
and the loss lasts as long as the outage, which is always longer than the
recovery budget.

None of it is hidden. The report card grows a `PARTITIONS` block naming the
pieces, a per-event count of what was excused, a section naming the pairs
that had no path and for how long, and a sentence when a restore brings a
stranded switch back. A program that black-holes a pair it could still
reach, or stays broken after the restore, still fails.

One limit worth knowing: no schedule ever has two links down at once, so
"the waist is down *and* a ring link is down" cannot currently be expressed.

## Making a world harder

Three things drive difficulty, and they compose.

**Longer paths.** `--extra-links 0` strips a family to its skeleton. A
ring becomes a plain ring, which at 30 switches has a diameter of 15. A
reroute has to propagate across all of it. Raising `--switches` does the
same thing more bluntly.

**A tighter deadline.** `--recovery-budget-ms` is how long a program gets
to restore delivery after each event. The shipped schedules allow 1000 ms.
At 300 ms a program that converges lazily starts failing C4.

**Failures that actually hurt.** `--min-blast-radius N` refuses any link
whose loss reroutes fewer than N app pairs, so the schedule spends its
events on cuts that force real reconvergence instead of ones that move a
single pair. Ask for more than a world can offer and the error names the
hardest link it has, so the ceiling is one command away rather than a
bisection.

Blast radius here counts app pairs whose shortest-path hop count changes
when the link dies. That is the same definition the shipped schedules use;
`tests/generator.rs` checks ours against all fifteen of them.

**A cut nothing can route around.** `--partitions only` against `core_edge`
or `thin_waist` puts the world in two pieces for the whole down window.
There is no alternate path to find, so this is not a harder version of the
same question — it is a different one. What it measures is whether a program
keeps delivering to the pairs it can still reach, and how fast it routes to
a stranded region once the link comes back, which is harder than routing
around a region it already knows.

## The hard set

```sh
make gen-hard      # one hard world per family, three schedules each
make sweep-hard    # generate that set, then run all of it
```

Output lands in `worlds/generated/`, which is regenerated in place and
gitignored. Keep hand-written worlds elsewhere.

`core_edge` and `thin_waist` get a fourth schedule, `f004`: twelve events at
a 100 ms budget with the minimum quiet between them, so the world spends a
large share of the run in two pieces. The name matters — `sweep-hard` globs
`hard-<family>-f*.toml`, so a schedule called anything else is generated and
never run. `HARD_PARTITIONS_CORE_EDGE` and `HARD_PARTITIONS_THIN_WAIST` set
the policy per family, and setting either to empty drops the flag and gives
that world an ordinary schedule instead:

```sh
make gen-hard HARD_PARTITIONS_THIN_WAIST=          # ordinary cuts on that world
make sweep-hard HARD_STORM_COUNT=24 HARD_STORM_BUDGET_MS=80
```

Because there is only one bridge in a `thin_waist` world, its three `only`
schedules are the same cut at three different rhythms. That is a legitimate
experiment — repeated partition and heal cycles — but it is a choice, and
the knob above is how to get a ring-cut baseline on the same topology.

Expect failures. That is the point. As of writing, `examples/our_switch`
passes 22 of the 23 runs in the set. The one it loses is the `core_edge`
storm, `f004`, on delivery: 97.75% of the deliverable traffic against a
98.00% floor, with 198 real losses out of 8796. Recovery passes there,
24 of 24 events with a worst case of 93 ms against a 100 ms budget, so this
is a chokepoint effect rather than a routing bug — twelve events in under
four seconds, each one moving traffic off a core link that eight edge
switches depend on, costs packets even when every reroute is prompt.

`thin_waist` is the interesting pass. All four of its schedules deliver
100% of the deliverable traffic with a worst-case recovery of 0 ms, because
the only link that ever fails is the waist: there is nothing to reroute, and
the program neither black-holes the half it can still reach nor lags on the
rejoin. That is the result the criterion was rewritten to be able to state.
Counting the stranded traffic instead, as the scorer used to, those four
runs come out at 75-78% delivery against a 98% floor, and every event's
recovery time stretches to the length of its outage. They would fail on
physics, and the program's actual behaviour would be invisible.

Override the knobs on the command line:

```sh
make sweep-hard HARD_SWITCHES=40 HARD_BUDGET_MS=150
make sweep-hard HARD_COUNT=10                    # more events per schedule
make gen-hard HARD_FAMILIES="grid dumbbell" HARD_SEED=7
make gen-hard HARD_EXTRA_LINKS=4                 # loosen every family at once
```

Every run in a sweep writes its own simlog under `logs/`, named after the
failure schedule, so any one of them can be dragged onto the viewer
afterwards. A full `sweep-hard` is hundreds of megabytes of them. Pass
`LOGS=` when you only want the scores, or `LOGDIR=` to put one sweep's logs
somewhere of their own:

```sh
make sweep-hard LOGS=
make sweep-hard LOGDIR=logs/budget-150 HARD_BUDGET_MS=150
```

## Reproducibility

Same seed, same bytes. The generators hand-roll splitmix64 and FNV-1a
rather than use `rand` or `std`'s hasher, both of which are allowed to
change output across releases. A world that silently reshapes itself when a
dependency moves would be worse than no generator.

The seed alone does not determine the stream. The world's family and size
are folded in, so seed 7 at six switches and seed 7 at sixty do not draw
the same numbers. A schedule folds in a fingerprint of the world's edge set
and app placement, so two worlds with the same link count get different
timings. Neither fold includes `params`, so changing a duration or a
delivery floor does not reshape a topology or retime a schedule.

`--partitions` is not folded in either, for the same reason
`--min-blast-radius` is not: both are filters on the candidate pool rather
than inputs to the shuffle. A schedule cut with `--partitions forbid` is
byte-for-byte the one the previous version of this tool wrote, which is what
keeps `GENERATOR_VERSION` at 100 through the addition of two families and a
policy flag.
