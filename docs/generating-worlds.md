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

Four of the five are 2-edge-connected: no single link is a bridge. This is
not cosmetic. `Schedule::validate` refuses any failure that would partition
the world, so a topology with bridges gives the failure generator a smaller
pool to cut from, and a tree gives it nothing. Each family builds a
skeleton and a repair pass covers whatever bridges are left.

Two hubs rather than one in `hub_spoke`, for the same reason: a single hub
makes every spoke link a bridge. The shipped hub worlds are dual-hub too.

## `dual_hub`, and what it is for

`dual_hub` is the exception, and the only family with bridges on purpose.
Two hubs each carry their own spokes, and the hubs are joined by two routes
that share no link: one direct, one through a relay switch. So each hub has
**two ports that both lead to the other hub**.

That is the property being tested. A program that keys its forwarding state
by destination rather than by port has two ports to choose between here, and
has to keep both straight when one of them goes down.

The spokes are single points of failure and stay that way. Repairing those
bridges would attach every spoke to both hubs, which is just `hub_spoke`
again. The consequence is that only the three links between the hubs can
ever be cut, which is exactly where a schedule should spend its events.
Nothing enforces that by hand: a spoke cut would partition the world, so the
generator refuses it on its own.

`--extra-links N` adds N more relays, each forming another disjoint route,
so a hub ends up with `N + 2` ports toward the other side. Relays come out
of the same switch budget as the spokes.

This is the closest the world format can get to two parallel links between
one pair of switches. Actual parallel links are rejected by
`World::validate` as a duplicate declaration, so the two-route shape stands
in for them.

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

## The hard set

```sh
make gen-hard      # one hard world per family, three schedules each
make sweep-hard    # generate that set, then run all of it
```

Output lands in `worlds/generated/`, which is regenerated in place and
gitignored. Keep hand-written worlds elsewhere.

Expect failures. That is the point. As of writing, `examples/our_switch`
passes the grid, hub-spoke, and dumbbell worlds and fails all three
sparse-ring schedules on both delivery and recovery. It also misses the
delivery floor on one of the three `dual_hub` schedules while passing every
recovery deadline, which is a chokepoint effect rather than a routing bug:
all cross-half traffic funnels through the two hub routes, so losing one of
them costs packets even when the reroute itself is prompt.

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
