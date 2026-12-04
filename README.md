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
tab reads the statements and readings directly under `runs/` and ranks where
each world lost dollars. `make site` also saves the
read API's `/api/state` as `runs/state.json`; the Agreements tab shows who
covers each neighbour next round and which files wait on a signature, and the
Hardware tab shows credits, our items and the open lots with their winning bids.
Both show when the data was read.

Hardware also compares all six Auction 2 items in two passes: direct dollar
effects and conditional service/Trading scenarios. It uses the latest downloaded
round per world, reconciles replay bytes to billing meters, and distinguishes
measured exposure from modeled gains. Price, shared-cache partner count, and
repeat-round controls let the team inspect assumptions. See the
[Auction 2 dollar analysis](a4-notes/auction-2-dollar-analysis.md) for formulas
and limitations; no bids or program changes are made by this view.

The Hardware tab's **Shared-cache partners** view compares both installation
IXPs in each of the four worlds (three sector-mates and four adjacent-sector
seats at each). It joins the user-supplied Round 3 standings to exact team names,
then shows private-cache owners, private-cache funders, shared-cache partners,
other-world cache bids, and visible bid/signature activity. Ranks are a dated
performance snapshot, not a login/activity measure. **Refresh bids from read
API** makes one `na4.py state` read and updates the saved auction snapshot;
opening the page and changing filters use saved data without an API call.
Refreshes are manual and limited to one per 30 seconds. Failed refreshes retain
an explicitly labeled saved snapshot. The API reveals current winning bids,
not full bid history or other teams' owned inventory. Standings source:
`a4-notes/auction-2-standings-r3.json`; ranks do not refresh through the API.

**Urgent!** checks live state through the read-only API when opened or manually
refreshed. It lists missing/pending agreements in the team's priority order:
sector connectivity, other-neighbour connectivity, then at least one backup
purchase in each world. Peering or ordinary transit in either direction covers
connectivity. Signed coverage is checked against the next cutoff; file renewals
with explicit non-decline evidence count as **covered by expected renewal**,
with projected rounds and no request for new signatures. Declined or unknown
renewals remain visible, including when another agreement covers that partner.
Old-form agreements end without renewal. Withdrawal requests are flagged without
assuming cancellation. Pending files show whose signature is missing; covered
goals, renewal details and extras are separate.
The harness loads `NA4_KEY` from the server environment or the repository's
ignored `.env` file (also accepting its older `AGENT_KEY` name). Environment
configuration takes precedence; file contents are never executed or printed.
Without a successful API read, Urgent! clearly labels any saved data as stale.
It never polls or signs anything. Refreshes are limited to one per five seconds.

Money also shows previous settlement receipts,
counterpart traffic volumes, and aggregate outgoing traffic by neighbour.
The Traffic 3D tab shows class-coloured traffic and customer income, with
replay-based views for our homes and companies and our crossing between towns.
Own-customer replay traffic supports Mb or allocated actual income. Dollar
attribution splits each class's statement home/company income using the matching
observed endpoint volumes; it is an estimate, not measured per-destination
earnings. Income without matching observed traffic stays explicitly unallocated.
**Opportunity · remaining income** ranks missed home income and conditional
company-income gains from the statement. Company headroom assumes our q reaches
1 while rivals' inferred q-squared sum stays fixed. Its towers allocate those
class-wide gaps by expected counterpart demand; they do not locate measured
losses or predict net profit. Tier-1 spending remains separate. Already-earned
Calls income does not inflate the opportunity towers; local losses still count.
**Ideal expected · rules** adds rule-defined home, company and external demand,
with perfect delivery. Its Mb bars count local home/company traffic once; dollar
bars can show homes, companies, or both. Company scenarios include equal shares,
our q=1 with rivals unchanged, and the full-contract mathematical ceiling.
Company shares are allocated by expected traffic, not priced per Mb. The observed
comparison does not treat expected-minus-observed demand as measured loss. The company-only estimate
remains available separately. The Network tab
draws replay-observed links, average and peak usage, utilization, and local drops.
Its drop totals and node badges exclude intentional Tier-1 cost drops identified
from the recorded program, active routing/drop tables, and customer endpoint
class. Those exclusions remain visible separately. Unrecognized policy drops,
probe drops, and queue/network failures remain in the recorded-drop total.
Peak rates depend on the selected time window. Replays show our local network;
they do not establish remote delivery or dollars lost because of an outage.

The Traffic tab's **Transit and route exposure** panel compares buying, selling
and peering against recorded routes, the usual export rule and our current local
policy. It traces potential packet paths and checks a team-entered intended
destination set. See [transit exposure](docs/transit-exposure.md) for evidence
limits and offline build instructions.

The **Trading** tab compares Jane Street company q and contract income across
saved rounds, with our sector share and the other three ASes' inferred RMS q.
Individual rivals' q, income and destination coverage are unavailable. Its
outgoing destination table separates fully reached, partially reached, proven
success of uncertain extent, none on time, and unknown/unobserved outcomes.
On-time bounds reconcile replay traffic against each neighbour/arrival-epoch
Trading meter, including transit in the aggregate denominator. Unmatched buckets
and repeated exits remain uncertain. Company q counts both directions; this
outgoing reach table does not reconstruct q. The page documents its formulas,
saved source files and team-name snapshot timestamp, and makes no game API calls.

Save downloaded replays as `runs/replay-wN-rN.simlog`. The server searches
`runs/` recursively; use `--replay-roots` to select other locations. To serve
already saved data without refreshing the game API:

```sh
cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary --bin a4_traffic
python3 tools/site/server.py --roots runs --replay-roots runs
```

The microwave tab is a propagation model. Old agreement and Auction 1 hardware dashboards are archived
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
