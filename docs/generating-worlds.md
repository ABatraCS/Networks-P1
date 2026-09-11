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

| Family        | Shape                                  | Diameter at 24 switches |
| ------------- | -------------------------------------- | ----------------------- |
| `ring_chords` | Hamiltonian cycle plus chords          | 12 with no chords       |
| `grid`        | Near-square row-major mesh             | 8                       |
| `hub_spoke`   | Two hubs, every spoke on both          | 2                       |
| `dumbbell`    | Two rings joined at a narrow waist     | 11                      |

Every generated world is 2-edge-connected: no single link is a bridge.
This is not cosmetic. `Schedule::validate` refuses any failure that would
partition the world, so a topology with bridges gives the failure generator
a smaller pool to cut from, and a tree gives it nothing. Each family builds
a skeleton and a repair pass covers whatever bridges are left.

Two hubs rather than one, for the same reason: a single hub makes every
spoke link a bridge. The shipped hub worlds are dual-hub too.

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
sparse-ring schedules on both delivery and recovery, which is a more
useful signal than a clean sweep.

Override the knobs on the command line:

```sh
make sweep-hard HARD_SWITCHES=40 HARD_BUDGET_MS=150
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
