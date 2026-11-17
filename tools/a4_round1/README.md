# Round 1 local simulation

This builds four evidence-constrained reconstructions from the locally downloaded
`runs/a4-r1/log-w*-r1.log` and `statement-w*-r1.json`. It uses the existing A4
simulator, actual switch WASMs, settlement templates, and full-ring traffic
generator. It never accesses the game website.

**The local ports and offered routes match the logs exactly. Traffic, remote
networks, and physical failure schedules remain approximations. These are
experiments, not exact replays or predictions of graded score.** Findings and
missing inputs: [Round 1 simulation report](../../obsolete/a4-notes/round-1-simulation.md).

## Saved world pages and ledger

`python3 tools/a4_round1/world_snapshots.py` reads the four local `Worlds*.html`
files in `runs/a4-r1/` without executing JavaScript or accessing a URL. It writes
the [seat index and per-world Markdown](../../obsolete/a4-notes/worlds/seat-index.md),
[known link endpoints](../../obsolete/a4-notes/worlds/round2-links.md), JSON equivalents,
and [cost comparisons](../../obsolete/a4-notes/worlds/cost-comparisons.md). Ledger rows
come from the Astra-reviewed `ledger_links.json`; W4 observed costs use the
local `readings-w4-r1.csv` and statement when present.

Each `world-N-links.md` also preserves agreement roles and round status, ledger
terms, pending offers, installed cross-ring links, and inferred IXP attachments.
Pending offers and possible physical connections are not treated as signed links.
Each generated Markdown file records source HTML modification times in
America/Chicago as capture-time proxies, separately from its generation time.
The JSON source metadata retains these times and content hashes. Regeneration
does not refresh an observation; later placements require newly saved HTML.
For archived sources, matching hashes in `runs/artifact-sha256.json` preserve
the original timestamp across Git checkouts, which otherwise reset file mtimes.

World identity comes from the saved `mapdata`, not the filename. Equivalent
copies of one world are deduplicated using the latest recorded observation-time
proxy, with the other source hashes retained in `equivalent_sources`. Conflicting
copies stop generation; select exactly one file per world with four repeated
`--snapshot PATH` arguments instead of silently mixing observations. The Nov 12
02:21 saves include equivalent W3 payloads in `Worlds.html` and `Worlds3.html`.

After refreshing the world references, regenerate the local agreement dashboard
with `python3 obsolete/a4-notes/agreement-dashboard/build.py`. This updates its local
`page.html` only; publishing a hosted copy is a separate action.

These saved maps and ledger entries describe **Round 2 preparation**. They
resolve team identities and later hardware/agreements but do not fill in the
missing Round 1 global agreement graph. The existing Round 1 simulator inputs
are intentionally unchanged by this conversion.

## Run

From the repository root, with Rust/WASM dependencies already cached and Python
`toml` installed:

```sh
# Generate native simulator world files, validate their actual initialization,
# and run 8 scenarios: 4 worlds x 2 background agreement assumptions.
python3 tools/a4_round1/sim.py --run

# Add the wider pass/IXP failure hypothesis (16 scenarios).
python3 tools/a4_round1/sim.py --run --failures isolated grouped

# Separate, lower-confidence remote-crossing hypothesis from sampled drops.
python3 tools/a4_round1/sim.py --run --background mesh --failures sampled \
  --out target/round1-reconstruction-sampled

# Compare a candidate on identical assumptions and random seed.
# Keep its results in a separate directory.
python3 tools/a4_round1/sim.py --run --program submission/switch.wasm \
  --out target/round1-candidate

# Sensitivity to traffic, or to another hypothetical peer program.
python3 tools/a4_round1/sim.py --run --background mesh --seeds 0 1 2 \
  --out target/round1-seeds
python3 tools/a4_round1/sim.py --help

python3 -m unittest discover -s tools/a4_round1 -v
```

Omit `--run` to generate/validate without running traffic. `--worlds 3` limits
the scenarios to W3. `--replay` adds full **synthetic** `.simlog` files, which can
be large. `--jobs` controls independent simulator processes (default 2).
`--peer-program PATH` replaces the supplied starter in other ASes; this is a
hypothesis about their behavior, never their actual uploaded program.

The default program is rebuilt from committed revision
`e69c860d722a9a4be24cd0de77ea9be447fc7c0f` with diary tag `11101941` in an
isolated directory. That revision contains the Round 1 diary implementation and
does not contain the current uncommitted home-Tier-1 filter. **Matching a build
tag does not establish equality with the uploaded binary.** The runner records
the rebuilt SHA-256 and never overwrites `submission/switch.wasm` or edits the
working switch sources. All Cargo commands use `--offline`.

## Outputs

Generated/binary artifacts go into `target/` by default. The initial result
snapshots and historical WASMs are explicitly archived in Git at the user's
request; compiler caches and other newly generated outputs remain ignored.

| File | Purpose |
|---|---|
| `observed/wN/*.csv` | Entire original log decoded using `a4_diary` |
| `evidence.json` | Original statements, borders/routes, local alarms, remote drop samples, source hashes |
| `manifest.json` | Program provenance, assumptions, estimated failure times, validation checks, world/binary hashes |
| `wN-*.toml` | Full native world; program paths are absolute to this checkout |
| `wN-*.failures.toml` | Explicit estimated failures, runnable with `--failures` |
| `wN-*.snapshot.json` | A4Info from the real simulator and actual WASM policy evaluation |
| `wN-*.statement.json` | Full simulated statements for all 32 ASes |
| `wN-*.txt` | Simulator output, including controller/policy failure status |
| `comparison.json`, `comparison.csv` | Per-class volumes, quality, revenues, costs, utility and residuals |

For example, once generated, W1 is an ordinary simulator invocation:

```sh
target/release/competitive_net_sim run-a4 \
  target/round1-reconstruction/w1-mesh-isolated-seed0.toml \
  --failures target/round1-reconstruction/w1-mesh-isolated-seed0.failures.toml \
  --json target/round1-reconstruction/manual-w1.json
```

The runner aborts on a port/route mismatch, failed policy, unsettled routes,
settlement failure, or stopped switch program. A candidate deliberately changing
the selected AS paths may fail the original-route comparison: inspect that
change explicitly before using these fixtures as its benchmark.

## Assumptions you can change

- `mesh`: all physically adjacent **other** ASes peer. Our agreements remain
  exactly those observed. `sparse`: no agreements beyond our observed ones.
  Neither is a statistical confidence bound on the live world.
- `isolated`: only locally detected links fail. Estimated starts subtract the
  detector timeout and round to 100 ms; restores subtract about 10 ms and round
  to 100 ms. See the report for the exact estimates.
- `grouped`: additionally fail our pass-mate's crossing and the affected remote
  peer's other IXP connections. This is one interpretation of local alarms.
- `sampled`: start with `grouped`, then assume unexplained remote hub
  `link_down` samples came from its crossing. Approximate windows run from
  500 ms before the first report to the last report, rounded outward to 100 ms.
  These are **not bounds** on the physical outage: sampling and delayed replies
  hide its beginning/end and the failed egress is absent.
- `none`: remove all modeled failures as a control, not a Round 1 reconstruction.
- All scenarios use the supplied 10-second, `mb_scale = 0.1` full-ring workload.
  Logs and money are consistent with that scale/duration; the official settings
  are not included in the download. Seeds are explicit synthetic choices.
- W4's AS 19 is a **transit customer** of our AS 13. Its actual terms are missing.
  Default `--transit-price 0` preserves routing without fabricating a price.
  Peering uses the zero-payment template. This does not establish the actual
  signed templates, caps, refunds, or terms. Change the generated TOML when
  those are supplied, and retain the changed files with your results.

Two separately labeled JSON diagnostics address unknown economic inputs:

1. `utility_at_observed_settlement` replaces the simulated net settlement with
   the observed one ($79.12 received in W4, zero elsewhere).
2. `utility_at_observed_settlement_and_competitor_q` additionally holds the
   other three ASes' combined company quality fixed at its observed implied
   value: `sum(other_q²) = our_q² * (contract / our_payment - 1)`.

These diagnostics are conditional calculations. Competitor quality and
settlements can change when your program changes; neither diagnostic is an
actual full-world counterfactual. No live floor/par is used to manufacture a
simulated graded score.

For traffic diagnosis, the helper can generate **only** the open-loop sources,
without forwarding, to obtain offered volumes for a candidate seed:

```sh
target/release/examples/a4_round1_snapshot worlds/practice/full.toml 1 \
  --traffic-only 0
```

That shortcut was checked against a complete seed-0 simulation for all 32 ASes.
It does not recover the website seed or prove the same packet trace from matching
aggregate counts.
