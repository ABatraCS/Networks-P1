# World 1: Anycast Badgers buys transit

Offline draft requested by the team. A person must review, upload and sign it.
The user explicitly delegated selection of upper-end terms after comparison
with other arrangements. No website action was taken.

- Buyer: Anycast Badgers (AS2 in the saved World 1 map).
- Seller: JalebiStreet (AS5).
- Price: **$1.25 per metered Mb crossing between the parties, either direction**,
  including direct traffic and traffic subsequently late or lost.
- Maximum payment: **$900 per round**, enforced in code and in the deal metadata.
- No fixed fee, refund or payment from JalebiStreet to Badgers. No traffic pays zero.
- Three-round term, then renewal for three rounds under the platform rules unless declined.
- This is transit over announced routes, not a promise of universal reach or an SLA.

## Evidence and price choice

Source: `runs/api/state.json`, saved API `as_of` **2026-11-17T04:28:29Z**
(November 16, 2026, 10:28:29 PM Central). Not refreshed live in this session:
`NA4_KEY` was unavailable. A frozen copy and hashes are under `runs/badgers-w1/`.
Check current facts manually before uploading.

Refresh: the user saved `runs/badgers-w1/live-state.json`, API `as_of`
**2026-11-17T06:12:47Z** (November 17, 12:12:47 AM Central). Badgers remains
AS2, marked human, with no World 1 agreement file naming us and Badgers.
Their World 2/3 replacement peerings remain open and unsigned by Badgers.
The $1.25/Mb GPT 2 proposal (file 518) is now **withdrawn**; its prior terms
below are historical evidence of a proposal, not a current offer or accepted
market price. The reason for withdrawal is not given. Stray Lanterns signed
World 1 peer file 613, adding an agreement absent from the earlier simulation.
The existing three-round Badgers WASM is unchanged. The kit results below
remain comparisons using the older saved topology, not the refreshed state.

The snapshot marks Badgers `ai: false`. Older free peering agreements 277 and
283 were signed in Worlds 3 and 2. World 1 free-peering offers 138 and 876
lapsed. Their replacement files 622 and 616 in Worlds 3 and 2 were still open,
with Badgers unsigned. This establishes prior participation, not present
attention, intent, or willingness to accept a paid offer. No evidence here
supports the reported "LLM imposter" belief.

These are our team's visible arrangements, not a market-wide survey or access
to other teams' private terms. Every row below is as of the snapshot above.

| Arrangement | Status in snapshot | Price per Mb | Cap | Other terms |
|---|---|---:|---:|---|
| W1 Claude 1 -> us, old agreement 538 | Signed historical transit purchase | $0.25 | $150 | No refund listed |
| W4 us -> 123455, old agreement 202 | Signed historical transit sale | $0.50 | $400 | $50 refund below 90% on time |
| W3 Lucky Comets -> us, old agreement 518 | Signed historical transit purchase | $0.70 | $250 | $50 refund below 70% |
| W2 RedBull -> us, old agreement 432 | Signed historical transit purchase | $0.80 | $300 | No refund listed |
| W2 123455 -> us, old agreement 423 | Signed historical transit purchase | $0.85 | $800 | $10 refund below 70% |
| W4 dinnyrob19 -> us, file 555 | Open proposal; we had not signed | $1.20 | $2,000 | No refund, one round |
| W4 us -> GPT 2, file 518 | Open proposal; GPT 2 signed, we had not | $1.25 | $900 | $25 refund below 60%, three rounds |

Arrows in this table mean provider -> customer. Old agreements and agreement
files have separate ID namespaces. Historical signatures do not establish
current renewal or current market acceptance of those terms.

**Choice:** $1.25 uses the highest observed proposed transit rate. The $900
cap uses file 518's ceiling. No refund follows the usage-only structure in
file 555; it is more favorable to us than file 518's refund provision. The
team selected a three-round renewable term, matching the duration of file
518. These are selected draft terms, not measured
optima. The cap binds at 720 Mb, after which additional traffic earns no
additional settlement revenue while still using our capacity.

The local `rules.json` is `provisional: false` and sets Tier-1 at $1.50/Mb.
$1.25 is $0.25 below that nominal price. That difference is not a guaranteed
saving: not every charged byte would otherwise traverse Badgers' Tier-1,
and free peering, congestion and delivery quality change the comparison.

An optimal offer would maximize expected incremental utility, accounting for
the probability of acceptance at price p, routed volume, the cap, displaced
customer traffic and any subsequent changes to other agreements. We cannot
identify that acceptance function, Badgers' actual alternatives or their
network policy from this snapshot. With fixed volume below the cap, a move
from $0.85 to $1.25 raises settlement revenue by 47.1% if accepted, but an
acceptance probability below 68% of the lower-price probability erases that
advantage (ignoring other utility changes). Calling either price a Nash
equilibrium or a uniquely optimal price would be unsupported.

Rule R33 permits reversal of sham transfers or payments far from traffic
value. This draft charges measured transit traffic and describes every
charge in the embedded clauses; local validation is not course approval.

## Local validation

Four tests execute the actual WASM through the simulator settlement runtime:
embedded metadata/imports/size; payment direction and byte accounting;
zero traffic with history; cap boundary and extreme counters. State is
preserved, with no hidden change to price across rounds.

Six conditional full-ring runs used seed 0, the five signed World 1 file
peerings (IDs 612, 571, 420, 99, 5), and our existing local switch artifact
in AS5. Other ASes, including AS2, used the supplied starter. Compared
no Badgers deal, free peering, and this transit draft, both without failures
and with `worlds/practice/failures/storm.toml`.

| Failure scenario | Deal with Badgers | Our utility | Badgers utility | Badgers pays us |
|---|---|---:|---:|---:|
| None | No deal | $2,075.61 | -$78.75 | $0 |
| None | Free peering | $2,157.99 | $269.99 | $0 |
| None | Transit draft | $2,774.57 | $1,430.41 | $650.10 |
| Storm | No deal | $2,059.37 | -$11.17 | $0 |
| Storm | Free peering | $2,141.76 | $391.48 | $0 |
| Storm | Transit draft | $2,728.18 | $1,434.45 | $623.60 |

All runs settled their routes with no program, policy or settlement errors.
These runs used the original one-round metadata. The team subsequently
changed the renewable term to three rounds; the per-round payment code is
unchanged, and the updated WASM passed the same settlement and metadata tests.
These are synthetic kit outcomes, not live forecasts or exact replays. The
model omits other teams' agreements, actual programs, installed hardware,
open offers and old-form agreements (including the separate LAN Lords
arrangement). It is especially favorable to a transit seller because the
buyer has no modeled alternative deals. The supplied storm is one failure
schedule, not the actual next round. Existing source or local build does
not establish website deployment.

There are no AS2-AS5 border rows in our saved World 1 Round 2 readings.
Applying this usage charge to that disconnected history would pay zero;
it cannot estimate traffic after adding the deal.

Inputs, stdout, statements, settlement results, `summary.json`, and SHA-256
provenance are in `runs/badgers-w1/` (ignored local artifacts). To rerun one
of the saved worlds, from the repository root:

```sh
target/release/competitive_net_sim run-a4 runs/badgers-w1/transit.toml \
  --failures worlds/practice/failures/storm.toml \
  --json runs/badgers-w1/transit-storm.json \
  --agreements-json runs/badgers-w1/transit-storm-payments.json
```

## Build and manual proposal

From the repository root:

```sh
cargo build --offline --locked --release --target wasm32-unknown-unknown \
  --manifest-path examples/agreements/badgers_w1/Cargo.toml
cargo test --offline --locked --release --test a4_badgers_agreement
cp examples/agreements/badgers_w1/target/wasm32-unknown-unknown/release/agreement_badgers_w1.wasm \
  examples/agreements/badgers_w1/w1-transit-anycast-badgers.wasm
```

Human to-click list:

1. Check current World 1 counterpart, agreements and available routes. Review
   these terms; uploading proposes the agreement and signs for our team.
2. On Agreements, upload `w1-transit-anycast-badgers.wasm`, attaching
   `src/lib.rs` as its source. Do not attach our switch program.
3. Check the displayed parties, transit direction, $1.25/Mb rate, $900 cap,
   three-round renewal term and test payments. This is a paid transit offer.
4. Badgers must sign manually on their side before the cutoff. Check its
   resulting status; nothing in this local build proves acceptance.

The saved race-control message 651 moved Round 3's cutoff to November 17
at 10 PM Central. This supersedes the older handout's 10 AM time in that
snapshot; verify the current website cutoff before acting.
