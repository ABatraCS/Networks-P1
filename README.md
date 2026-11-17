# NetworkArena — Assignment 4 kit: Take It Live

Our default submission is [`examples/a4_switch`](examples/a4_switch/README.md),
which integrates our A2 class queues and internal link failover with A4 routing.
Run `make program` to build `submission/switch.wasm`, `make test` for A4 unit tests,
and `make practice` to compare it with the supplied starter in practice worlds.

Your team runs one AS in each of four worlds. You write one program,
`switch.wasm`: it runs on every switch of your AS (exit, queueing,
failover), and it holds your routing policy (which route you use to each
destination, and which you announce to each neighbour). Agreements and
bids are made on the website. Until you sign agreements, every AS reaches
the others only through the Tier-1.

The assignment is in the handout (updated Sat Nov 7); its last section is
the A4 rule book. The hardware handout (hardware, auctions, Auction 1)
adds to the rule book. Give the rule book, the hardware handout and
rules.json to your AI agent. `docs/a4-api-guide.md` is your
API.

## Layout

```
src/  switch_program_types/  switch_program_sdk/   the simulator and the SDK
examples/a4_starter/         the supplied baseline (router.rs has the helpers,
                             policy.rs the usual routing policy)
examples/a4_tier1/           the Tier-1's program: part of the world, not yours
examples/a4_switch/          our A4 default: template routing, class queues, internal failover
examples/agreements/         agreement files to start from (Round 3 on): transit, peering,
                             paid_peering, backup, ramp, club, joint_bid
tests/fixtures/learning_switch/  A1 SDK/WASM integration fixture
obsolete/                   historical examples, notes, snapshots and experiments
harness/                    coaching workspace and per-world planning pads
a4-notes/                   current references and original round evidence
worlds/practice/             the practice world (practice.toml, a small ring) and full.toml (the
                             full ring you play on); failures/landslide.toml fails two crossings
rules.json                   local numerical rules (provisional: false; later updates still need supplied evidence)
viewer/                      browser replay of a run
docs/                        the A4 API guide and the simulator reference
```

## Setup

```sh
rustup target add wasm32-unknown-unknown
cargo build --release
(cd examples/a4_starter && cargo build --release --target wasm32-unknown-unknown)
(cd examples/a4_tier1 && cargo build --release --target wasm32-unknown-unknown)
```

The practice world runs the starter in every AS and the Tier-1's program
in the Tier-1, so build both before the first run.

## Run the practice world

Everyone on the starter:

```sh
./target/release/competitive_net_sim run-a4 worlds/practice/practice.toml
```

Your program in AS 1, the others on the starter:

```sh
./target/release/competitive_net_sim run-a4 worlds/practice/practice.toml \
  --program YOUR_SWITCH.wasm --as 1
```

Each AS gets one line: utility, value (homes and companies), settlements in
and out, the Tier-1 fee, and how much home traffic arrived on time. Add
`--json statement.json` for every AS's full statement.

The full ring (8 exchange points, 32 ASes, everyone on the starter) takes
about five seconds; use `worlds/practice/full.toml` in any command here.

With a landslide: the crossings of AS 1 and AS 2 fail from 3 s to 7 s.

```sh
./target/release/competitive_net_sim run-a4 worlds/practice/practice.toml \
  --program YOUR.wasm --as 1 --failures worlds/practice/failures/landslide.toml
```

## Write your program

Edit `examples/a4_switch/` for our submission. `src/lib.rs` selects exits and
updates routes, `src/queues.rs` sets the class queues, and `src/control.rs`
detects internal link failures. See its [README](examples/a4_switch/README.md)
for the integration details and remaining limits.

The routing policy lives in `examples/a4_switch/src/policy.rs`, initially copied
from the A4 starter. It follows the usual rule: `rank` picks the
route your AS uses to each destination, `announce` decides which
neighbours hear about it. Delete the `policy_program!` line and you get
the usual rule anyway. `docs/a4-api-guide.md` says how for both.

```sh
make program
# -> submission/switch.wasm
```

Upload `submission/switch.wasm` manually and check the website's dry-run result.

## Team tools site

```sh
make site
```

Serves the team tools on <http://127.0.0.1:8356> (localhost only). The Money
tab reads the statements and readings under `a4-notes/RoundLogs` and
`runs/a4-r1` and ranks where each world lost dollars. `make site` also saves the
read API's `/api/state` as `runs/api/state.json`; the Agreements tab shows who
covers each neighbour next round and which files wait on a signature, and the
Hardware tab shows credits, our items and the open lots with their winning bids.
Both show when the data was read. The Traffic 3D tab draws each world's ring
with every AS extruded by the home income at stake in our traffic with it
(inbound by origin AS from the switch diaries, outbound by next-hop AS from the
meters), and reconciles the total against the statement. The microwave tab is a
propagation model. Old agreement and Auction 1 hardware dashboards are archived
under `obsolete/a4-notes/`. `make test-site` runs the active site tests.

Start with [current notes](a4-notes/README.md) for maintained references; consult
[the archive index](obsolete/README.md) for historical evidence. The harness does
not replace the simulator, analysis tools or original downloads.

## Watch a run

Add `--log run.simlog` to any run, then serve the viewer over HTTP (opening
the file directly will not work: it loads wasm as a module):

```sh
python3 -m http.server -d viewer/web 8080
```

Open <http://localhost:8080> and drag `run.simlog` onto the page. A full
run's replay is large; `--until-ms 3000` keeps it short.

## Reference

| File | What it covers |
|------|----------------|
| `docs/a4-api-guide.md` | A4: what a switch is told, the three decisions, settlement programs, the practice world, hardware you bought. |
| `docs/switch-programs.md` | The SDK, the TinyVM text format, the raw wasm ABI. |
| `docs/LIMITS.md` | Fuel, output size, buffers, queues. |
| `docs/tinyvm.md` | The data-plane instruction set. |
| `docs/sim_log.md` | The `.simlog` format and the viewer. |
