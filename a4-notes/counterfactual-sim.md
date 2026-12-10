# Counterfactual simulator (tools/cfsim)

Built 2026-12-04 (Fri, before the Round 7 cutoff at 22:00 CT). It answers "what would Round 6 (or Round 7) have
paid us if we had changed X?", where X is our switch program, our agreements or our hardware. It rebuilds each of
our four worlds as a local `run-a4` world, runs our real switch wasm in our seat, and prints our statement lines
(value, homes and companies by class, Jane Street q, settlements by agreement, Tier-1 fee, utility, score on that
round's floor/par) for a baseline and any number of variants, averaged over traffic seeds, with paired differences.

It reads local files only. It never reads or acts on the website; the one website-derived input that changes each
round is the state snapshot a person (or `na4.py state`) saves.

Everything here is a model of the game, not the game. **Other teams' agreements, programs and most failures are
unknown**, and they move our numbers as much as our own choices do (see Validation). Treat differences between two
variants on the same seeds as the output, not the absolute utility. Numbers for any decision must be checked on
the website first.

## Files

| Path | What |
|---|---|
| `tools/cfsim/cfsim.py` | Everything: `infer` (data to assumptions), `run`, `diff`, `validate` |
| `tools/cfsim/assumptions/wN-rR.json` | One editable assumptions file per world and round. Every entry has a `source` |
| `tools/cfsim/known/extra.json` | Facts typed in by hand: Auction 3 hardware, ledger pairs between other teams |
| `tools/cfsim/overlays/*.json` | Variants (switch wasm, add/drop/relabel agreements, add hardware, failure mode) |
| `tools/cfsim/wasm/` | `r6-switch-5a26710c.wasm` (the Round 6 build, see below); `r7-snapshot-{base,lastresort,split}.wasm` |
| `tools/cfsim/variants/*.patch`, `SNAPSHOT.txt` | How the two variant wasms differ from the snapshot of `examples/a4_switch` |
| `runs/state-2026-12-04T2032Z.json` | The read-API state used (as_of 2026-12-04T20:32:46Z), copied from a scratch read |
| `target/cfsim-runs/<tag>/seedN/` | Each run: `world.toml`, `failures.toml`, `statement.json`, `readings/`, stdout |
| `target/cfsim-cache/` | Decoded diaries and replay link events (rebuilt on demand) |

## Commands

```sh
cargo build --release                                     # the simulator, once
cargo build --locked --release --manifest-path tools/a4_replay/Cargo.toml --bin a4_diary --bin a4_traffic

# 1. Data -> assumptions (rerun after every new download; then re-apply hand edits, see "Repeat next round")
python3 tools/cfsim/cfsim.py infer --world 3 --round 6 --state runs/state-2026-12-04T2032Z.json
python3 tools/cfsim/cfsim.py infer --world 3 --round 7 --state runs/state-2026-12-04T2032Z.json \
    --program tools/cfsim/wasm/r7-snapshot-base.wasm

# 2. Validate a past round against its statement, readings and border report
python3 tools/cfsim/cfsim.py validate tools/cfsim/assumptions/w3-r6.json --seeds 1,2,3

# 3. Baseline vs variants (same seeds, paired), with our chosen route per destination
python3 tools/cfsim/cfsim.py diff tools/cfsim/assumptions/w3-r7.json \
    --overlay tools/cfsim/overlays/w3r7-lastresort-as3.json \
    --overlay tools/cfsim/overlays/w3r7-split.json --seeds 1,2,3,4,5,6 --routes

# One variant alone
python3 tools/cfsim/cfsim.py run tools/cfsim/assumptions/w1-r7.json --overlay tools/cfsim/overlays/w1r7-mw-ixp5-none.json
```

Switches: `--others none|peer_shared_ixp` (other teams' default deals), `--failures observed|storm|observed+storm|none`,
`--jobs N` (parallel runs; one run is ~7 s on 3-4 cores), `--json out.json` (per-seed numbers).
Run time: 3 seeds of one config ~15 s; a 3-variant, 6-seed diff ~2 min.

Overlay keys: `program_us`, `programs` {AS: wasm}, `add_agreements` / `drop_agreements` [ids] /
`drop_agreements_all` / `relabel` [{id, links}], `add_other_agreements`, `drop_inferred`, `add_hardware` /
`drop_hardware`, `others_default`, `failures` {..}. An agreement is
`{"id", "links": [[A, B, "peer"|"transit"|"backup"]], "cap", "settle": {"model": ...}}`; for transit and backup
the first AS buys from the second. Settle models: `none`, `transit` (`price`, `free_mb`; optional
`min_on_time`/`refund`), `transit_on_time` (price per on-time Mb; either transit model takes an optional volume tier, `price` up to `base_mb` and `above_price` beyond), `backup` (`price_web` … per on-time returned Mb,
late Mb refunded), `cache_access` (`price`, `cache_mb`, scaled by the on-time share of our Web+Video to them).

## How a world is rebuilt (the process, step by step)

`infer` writes the assumptions file; `build` (inside run/diff/validate) turns it into a world. Each step, its source,
and what is inferred:

1. **Map and traffic: `worlds/practice/full.toml`.** The kit says it has the game's map and traffic pattern. Checked:
   our offered Mb in the sim (W3: Calls 28, Video 1265, Web 508) match the R6 statement (32, 1263, 515), and the
   all-starter, no-agreement run (the game's floor) gives W3 $139 ± 12 against the statement's floor of $161. The
   world seed is the traffic seed (each app's Poisson stream); seeds 1, 2, 3, … stand in for the round's unknown
   draw. AS numbers, sectors and switch ids are the game's.
2. **Seats and teams: state `worlds[N].map`.** Team name to AS per world (team names differ per world).
3. **Programs.** Our seat runs the chosen wasm; every other seat runs `examples/a4_starter` (the usual rule; no
   failover and no backup use, see Gaps). Editable per AS in `programs`.
   - Round 6 build: `submission/switch.wasm`, sha256 `5a26710c…`, 287,874 B, built 2026-11-30 21:58 CT from
     4424b8d. No switch commit or rebuild exists between then and the R6 cutoff (git log/reflog, wasm mtime), so
     this is taken as the R6 program. Not proven: the read API does not expose the submitted program, and the
     real log header (`version=6 build=0`) does not identify a build. Simulated W3 routes at t=0 match the real
     R6 diary exactly (every destination, label and AS path), which supports it.
   - Round 7 snapshot: `examples/a4_switch` copied at 2026-12-04 14:53 CT, including another session's uncommitted
     edits (`cache_access.txt`, `src/cache_access.rs`, gate tests; `variants/SNAPSHOT.txt`). Built in
     `target/cfsim-build/` with absolute SDK paths; the real directory was not touched. It is **not** necessarily
     what will be uploaded for R7.
4. **Hardware: the saved Worlds pages** (`runs/NetworkArena Grid · Worlds*.html`, saved 2026-12-02 16:58 CT,
   before the R6 cutoff; embedded `mapdata` JSON lists every AS's items). Modelled per `docs/a4-api-guide.md` §6
   and `tools/try-hardware.py`: second cable (+10 sim Mb/s on the crossing), links across the ring (switch 10a+5,
   hub link 5 or 10 sim Mb/s at 12/22 ms, 20 Mb/s far ports to every hub at the far IXP), low-latency access
   (2 ms), content cache and shared cache (`try-hardware` cache, 40%), buffer (both hubs, which switch is unknown),
   program memory, repair crew (halves that AS's outages). Our shared caches' partners come from the state
   (`hardware[].partners`; the n-th map row is paired with the n-th installed cache). **Not modelled**: private interconnects (partner not shown), other teams' shared-cache
   partners (modelled as a cache for the owner only). Round 7 adds `known/extra.json`: W3 Rapid Otters' microwave
   IXP 7 → IXP 3 (lands at our IXP 3), W4 repair crews for RedBull and Stray Lanterns and a GPT 2 shared cache.
   W4 Toyotathon's consortium cable is left out (landing IXP unknown).
5. **Our agreements: state `agreement_files`.** Every signed file whose `in_force` covers the round; for a round
   after `in_force` ends, the file is **assumed renewed** unless `renewal_declined_by` is set (written in each
   entry's `source`). Links and labels come from `links` (names mapped through `parties_as_written`); the game's
   label for a pair is the first file by id (`src/a4/mod.rs` `rel()` takes the first matching link), which the sim
   reproduces by writing agreements in id order. This matters: in W3 R6 peer #1060 (id < #1544) kept 123455
   labelled peer, as the real diary shows. Payment terms are parsed from `terms` into a settle model and computed in
   Python on the sim's meter readings (the sim's own agreement programs are all the peering template, so it only
   creates the routes). Joint-bid files (no links) are skipped.
6. **Other teams' agreements (unknown).** Three layers, in this order:
   - Inferred from our switches' logged AS paths (`runs/log-wN-rR.log` decoded by `a4_diary`, `routes_offered.csv`,
     every record): in a path learned from a peer or customer, each next AS is a transit customer of the one
     before it (the usual rule only passes customer routes to peers); a path learned from our provider only shows
     that a link exists (label assumed peer). Only chosen routes are logged, so absence proves nothing.
   - Ledger pairs typed into `known/extra.json` (W1 #1696 Packet Lanterns–GPT 2, #1669 Silent Falcons–Toyotathon;
     W3 #1695 123455–GPT 2; W4 #1670 Silent Falcons–Toyotathon), label assumed peer, only for their rounds.
   - A default for every other pair: `others_default = peer_shared_ixp` (every two other ASes that share an IXP,
     including far ports of links across the ring, peer). `none` (Tier-1 only) is the alternative. Validation
     chose `peer_shared_ixp`: with `none`, W3 company income came out $866 too high and every border carried 2–9×
     the real Mb, because rivals with no deals deliver badly and route everything through us.
   - `others_isolated` (W1: network, AS8): an AS that peers only with its sector-mates by default. Evidence:
     `border-w1-r6.csv` shows network handed us 406 Mb of transit and took 472 Mb, all to itself, and it paid the
     $400 cap on #1614. Without it the sim had network pay us $0.
7. **Failures.** The game's schedule is secret; we see only our own links.
   - Our outages from the replay (`LinkFailed`/`LinkRestored` on links touching our switches; `a4_traffic`), else
     from the diary's hello-detected link records (W1 R6 has no replay; both hub logs filled at 5.0 and 7.5 s,
     so later outages are unseen). These times already include our repair crew.
   - Expansion: if our crossing was down for half of 2.7 s (we have a crew), it was a pass failure, so our
     pass-mate's crossing is failed too; a link to one neighbour hub failing alone means that hub's IXP port
     failed, so every IXP link of that hub is failed.
   - Neighbours' crossings: a neighbour whose own traffic came back to it through us (`returned` > 0 in
     `readings-wN-rR.csv`) had its crossing down in that 5 s epoch; assumed a 2.7 s pass failure centred in the
     epoch, with its pass-mate (W3 R6: Stray Otters, epoch 0; W4 R6: Anycast Owls, epoch 0).
   - Everyone else: a seeded sample in the Round 3+ shape (6 or 7 passes in different sectors for 2.7 s, one IXP
     port and one crossing for 3 s, each halved for an AS with a repair crew). Mode `observed+storm` for past
     rounds; `storm` (us included) for a future round, so each seed is a different weather draw.
8. **Score.** Our utility = sim value − sim Tier-1 fee + Python settlements; score uses the round's real floor and
   par from `runs/statement-wN-rR.json` (for Round 7, Round 6's, flagged in `score_ref.source`).

## Validation against Round 6

Run 2026-12-04 with the Round 6 build in our seat, final defaults (`peer_shared_ixp`, `observed+storm`,
W1 `others_isolated: [8]`), seeds 1–3. Outputs: `target/cfsim-runs/final-validate-wN-r6.txt`
(`validate` prints all of the below).

| World | Real utility | Sim utility (± sd) | Gap, final | Gap, observed failures only | Real / sim score | Value gap | Settlements real / sim | Tier-1 fee real / sim |
|---|---|---|---|---|---|---|---|---|
| W1 (AS5) | 3,125.5 | 3,290 ± 81 | +165 (+5%) | −109 (no isolation) | 100.5 / 106.0 | +200 | +95 / +19 | 354 / 313 |
| W2 (AS29) | 3,329.5 | 3,652 ± 82 | +322 (+10%) | +316 (before the cache-partner fix) | 110.4 / 121.3 | +403 | +227 / +70 | 238 / 162 |
| W3 (AS13) | 3,285.6 | 3,028 ± 40 | −258 (−8%) | −205 | 104.3 / 95.7 | −22 | +234 / +113 | 363 / 477 |
| W4 (AS13) | 3,592.8 | 3,279 ± 62 | −314 (−9%) | −260 | 128.5 / 117.3 | −166 | +82 / −98 | 300 / 268 |

"Observed only" is the same world with no sampled failures outside our borders. Adding the sample brings the
Video and Web on-time shares closer to the real ones (W1 Video 0.966 → 0.910 against real 0.863) but does not
shrink the utility gap: it grows in W1, W3 and W4. Both are reported; the sample is the default because the game
does fail 6–7 passes, a port and a crossing every round.

Other checks:

- **Floor** (all starter, no agreements, our hardware and failures): W3 sim $139 ± 12 against the statement's
  floor $161. Traffic, hardware and the Tier-1 model are about right before any agreement is involved.
- **Routes** (our chosen route per destination at t=0, sim vs the real R6 diary): W3 24 of 24 identical; W1 29 of
  31 (sim reaches 11 via Network Champions where the real diary has no route; 18 via peer 123455 where real went
  via Network Champions); W4 31 of 33 (27, 28 via LAN Lords in the sim, via GPT 1 or none in reality); W2 26 of
  33 (sim prefers GPT 1 for 13, 16, 18 where real used 123455, and the reverse for 21; sim has routes to 10 and 27
  via RedBull that real did not; real had a backup route to ourselves via bevo_baddies the sim lacks). Example
  (b) rests on W1, whose routes match well.
- **Homes**: Calls within $11–62 in every world. Video and Web on-time come out 5–11 points high in W1 and W2:
  the real worlds lose more of our home traffic in other networks than the sample does.
- **Companies**: Zoom, Netflix and Amazon within $45. **Jane Street is the worst line**: W2 +$210, W1 +$77,
  W3 −$60 (q 0.36 against 0.45). Our Jane Street income depends on rivals' Trading q, i.e. on their unknown deals
  and links, and on our own far routes.
- **Settlements, by counterparty**: exact or within $10 for W1 123455, W2 spatulameow, W3 jknetwork and
  spatulameow, W4 Bmobile and GPT 1. Off where a buyer's volume depends on its own routing: W1 network
  ($400 real / $238 sim) and Bmobile ($118 / $55), W2 Burst Lanterns ($400 / $144) and 123455 (−$258 / −$97),
  RedBull (−$40 / −$135), W4 GPT 2 and 123455 (real about twice the sim). W3 Stray Otters' backup ($94 / $0):
  the starter in their seat never uses a backup. W4 Anycast Owls backup: the sim pays us $42 in late refunds, the
  real file paid $0 (it probably floors at zero; our model does not).
- **Per-neighbour Mb** (readings, both directions within ±35%): W4 7 of 12 neighbours, W3 5 of 12, W1 3 of 11,
  W2 3 of 12. The misses are mostly transit volumes: neighbours that use us (or we use) as transit more than the
  default deals imply (W1 network, 123455, Network Champions; W2 Burst Lanterns, GPT 2, 123455; W3 Claude 2 and
  Anycast Badgers about 2× high, Stray Otters' backup half). With `others_default: none` most borders carried 2–9×
  the real Mb (W3 company income +$866).
- **Not done**: the border report's split of each neighbour's traffic into `to_them` and `announced` (transit) was
  read (it set W1 network's isolation) but not compared line by line against the sim, which does not write a
  border report; a replay-based comparison (`a4_traffic` on a sim `as-N.simlog` plus
  `tools/replay_analysis/transit.py`) is the next step. W3's Tier-1 Mb is +76 high in the sim, the other worlds
  low; with W3 Jane Street q −0.09, this points at far routes the real W3 had and the sim lacks.

What drives the gaps: (1) other teams' deals (default peering guessed, real ledger not used); (2) other teams'
programs (starter: no failover, no backup use); (3) failures beyond our borders (sampled).

## Worked example (a): W3 Round 7, 123455 last resort vs a left/right split

Question: with #1805 (we buy transit from Rapid Otters, AS30, $0.20 per on-time Mb, cap $120) and Rapid Otters'
microwave landing at our IXP 3, what changes if 123455 (AS3, #1544, $0.85/Mb above 100 Mb free, cap $800) is a
last-resort provider, or if providers are split by destination (sectors 6–7 via AS30, sectors 0–1 via AS3)?

World `assumptions/w3-r7.json`: R6 world plus #1805, Rapid Otters' microwave IXP 7 → IXP 3, #1060 (123455 peer)
and #1522 (jknetwork cache access) ended, every other file assumed renewed, ledger pair 123455–GPT 2 (#1695) as
peers, failures `storm` (each seed a different draw, us included), score on R6's floor/par. Our program: the R7
snapshot (`r7-snapshot-base.wasm`). Variants are one-line changes in a scratch copy (`variants/*.patch`).

```sh
python3 tools/cfsim/cfsim.py diff tools/cfsim/assumptions/w3-r7.json \
  --overlay tools/cfsim/overlays/w3r7-lastresort-as3.json --overlay tools/cfsim/overlays/w3r7-split.json \
  --seeds 1,2,3,4,5,6 --routes
```

| Line (mean of 6 seeds) | Current policy | 123455 last resort | Split |
|---|---|---|---|
| Utility | 3,101 ± 101 | 3,147 ± 97 | 3,101 ± 101 |
| Paired difference vs current | — | **+46.0** (sd 6.3; per seed +42, +52, +49, +46, +52, +34) | **0.0** (identical routes) |
| #1544 123455 (paid) | −141.0 | −89.5 | −141.0 |
| #1805 Rapid Otters (paid) | −24.9 | −35.7 | −24.9 |
| Value | 3,461.8 | 3,467.1 (+5.3; Jane Street +4.3) | 3,461.8 |
| Tier-1 fee | 291.9 | 291.9 | 291.9 |

Routes chosen (seed 1): with the current policy, destinations 1, 3, 4, 5, 6, 7, 8 go via AS3 (ties with AS30 on
path length go to the lower AS path, i.e. AS3) and 27, 28, 30 via AS30. Last resort moves 1, 3, 4 and 6 to AS30
(5, 7, 8 stay on AS3: AS30 offers no route to them). The split changes nothing because sectors 0–1 already go
via AS3 and the sector 6–7 destinations are reached through peers (Network Champions' microwave to IXP 6 via
AS11, and AS16), which rank above any provider; AS30 already carries 27, 28 and 30. Destination 24 has no route
but the Tier-1 in this reconstruction.

Caveats: the AS3 and AS30 route sets depend on their (unknown) deals; here both have the default peerings at their
IXPs (AS30 also at IXP 3 through its microwave). One program runs as AS13 in W3 and W4: the last-resort entry does
nothing in W4 (AS3 is not our provider there); the split rule would demote GPT 1 for sectors 0–1 and LAN Lords
(W4 AS30) is favoured for sectors 6–7 there. The last-resort entry is inert in W4 because there AS3 is not our
neighbour; the split rule's W4 effect was not run.

## Worked example (b): W1 Round 7, our microwave at each landing

Question: our W1 microwave (item #203, not installed yet) lands at IXP 5 (from hub 51, IXP 1) or at IXP 6 (from
hub 52, IXP 2). What is it worth with no agreement at the far IXP, and with settlement-free peering with one
far-side team?

World `assumptions/w1-r7.json` (R6 world, ledger pairs #1696 and #1669, every R6 file assumed renewed, including
#1139 Network Champions transit, network as `others_isolated`, `storm` failures), R7 snapshot wasm, seeds 1–3.
Each variant adds the microwave (50 Mb/s, 12 ms; far ports 200 Mb/s to every hub at the far IXP) and, for
`peerN`, a peering file with AS N. Output: `target/cfsim-runs/cf-w1-r7.txt` / `.json`.

```sh
python3 tools/cfsim/cfsim.py diff tools/cfsim/assumptions/w1-r7.json \
  --overlay tools/cfsim/overlays/w1r7-mw-ixp5-none.json --overlay tools/cfsim/overlays/w1r7-mw-ixp5-peer19.json \
  --overlay tools/cfsim/overlays/w1r7-mw-ixp6-none.json --overlay tools/cfsim/overlays/w1r7-mw-ixp6-peer23.json --seeds 1,2,3
```

Baseline (no microwave): utility 3,301. Paired utility differences (3 seeds, sd in brackets):

| Far IXP | No agreement | Peering with … |
|---|---|---|
| IXP 5 (from IXP 1) | −0.5 (0.7) | GPT 2 (17) +34 (6); RedBull (18) +30 (3); spatulameow (19) +72 (5); Wi-Fighters (20) +74 (5); Jumbo Comets (21) +58 (2); Packet Lanterns (22) +55 (1); jknetwork (23) +55 (2); dinnyrob19 (24) +56 (5) |
| IXP 6 (from IXP 2) | **+90 (11)** | Jumbo Comets (21) +111 (8); Packet Lanterns (22) +109 (16); jknetwork (23) +112 (11); dinnyrob19 (24) +113 (9); GPT 1 (25) +109 (16); Lucky Comets (26) +108 (13); Network Champions (27) +90 (11, same as none); bevo_baddies (28) +107 (5) |

Where it comes from:

- IXP 6 with no new agreement is worth +$90 because Network Champions (AS27), our W1 transit provider (#1139),
  sits at IXP 6: an agreement covers every link between the pair, so the microwave becomes a 12 ms path to our
  provider. Almost all of it is Jane Street (+$100; q 0.271 → 0.355). This assumes #1139 renews (in force R4–R6,
  no decline recorded at the read); checked with #1139 dropped (`overlays/w1r7-no1139*.json`): the IXP 6 microwave with no agreement then adds −$0.1. (In the same run, dropping #1139 itself moves utility by −$170, sd 17: −$370 paid, −$30 Jane Street, and lost delivery.)
  A peering file with AS27 adds nothing because #1139's transit label comes first.
- IXP 5 with a peer: +$30–74. spatulameow or Wi-Fighters peering also lowers our Tier-1 fee ($313 → $289) and
  raises Jane Street (+$20); sector-5 peers raise transit sales (#1531 Bmobile +$15) and lower #1139's bill by $24.
- The peer's own gain, and whether it would sign, are not modelled; the default gives every far-side team peerings
  at its own IXPs only.

## W1 Round 7 sales (the 15 transit offers, run 2026-12-04)

Question: what do the unsigned W1 R7 transit offers in `submission/transit_sell/` pay us, and what do they cost us?
They are bevo_baddies (AS28, $0.20 per on-time Mb, cap $120), the six IXP 6 teams (AS21–26, $0.70, cap $250) and
eight near neighbours' "xring" files (AS1, 2, 4, 7, 9, 10, 11, 12; $0.70 above 80 Mb free, 160 for AS7, cap $400).
World: `assumptions/w1-r7.json` plus our microwave IXP 2 → IXP 6. Seeds 1–3, `storm` failures. Every number below
is the mean of the 3 paired differences (sd in brackets).

```sh
JOBS=5 python3 tools/cfsim/sell_sweep.py 1,2,3 tools/cfsim/overlays/w1r7-sell-*.json   # ~15 min on 12 cores
python3 tools/cfsim/sell_sweep.py --parse                                              # microwave load per run
```

How it was modelled:

- Overlays are `overlays/w1r7-sell-*.json`. Each new file is `transit_on_time` (both directions, on-time Mb only,
  `free_mb`, cap), with id 910000+AS. That id is higher than any real file's, so an existing peering keeps the
  pair's label `peer`, as in the game.
- The withheld Network Champions routes are modelled exactly. Each signed buyer runs a rebuilt switch with its
  `signed.txt` buyer line (`wasm/r7-sell-*.wasm`, built from the R7 snapshot with `A4_SIGNED_LIST` pointing at a
  scratch list; the real `signed.txt` was untouched). The real policy code then treats the buyer as a customer
  even under a `peer` label, and gives it Network Champions' ($0.80) routes only at a price of $0.80 or more.
  Wasms: `mw` (lines for 21–26 and 28), `mw-xN` (those plus AS N), `all` (all 15), `xonly` (the 8 xring lines).
  sha256 prefixes: all f81155d2, mw 4478256f, mw-x1 641d40de, x2 f0465780, x4 08eac59b, x7 31bd2fef, x9 70e6407f,
  x10 e1e0f1e9, x11 c595fb4b, x12 c2ed79ee, xonly 00b22b0e.
- Control: `mw0ctl` (the `mw` wasm, no new agreements) equals `mw0` (snapshot wasm) to the cent on every seed.
  An unsigned buyer line changes nothing, and the rebuild matches the snapshot.
- Plain-peering runs (`pN`) use the snapshot wasm (no buyer line), so a peer gets only the usual rule's routes.
- Silent Falcons (AS11) holds **no peering with us**: four files lapsed unsigned (#805, #1250, #1279, #1603). Its
  xring file is therefore customer-labelled transit alone, and `mwall-p11` is its plain-peering comparison. The
  other seven near neighbours peer with us today.
- Microwave load is read from our replay: link hub 52 ↔ switch 55, 50 Mb/s, replay bytes × 10 = game Mb. "Full"
  means the share of 100 ms bins at ≥ 95% of capacity. Queue-full drops are counted at switch 55 (inbound; its
  other ports are the far ports at 4× capacity) and at 52 (an upper bound for outbound).

Results. dU is the paired utility difference, "recv" what that buyer pays us, and "mw" the microwave Mb in/out
with the share of bins full (inbound).

| Variant | vs | dU (sd) | recv | d#1139 paid | dJane Street | dValue | mw in/out, full | Buyer Mb us→x / x→us (on time) |
|---|---|---|---|---|---|---|---|---|
| Microwave, nothing signed (`mw0`) | — | 0 | — | — | — (q 0.355) | — | 217/14, 0% | — |
| Jumbo Comets 21 transit | mw0 | +192 (45) | 184 | −12 | 0 | −29 | 334/200, 8% | 176 (154) / 178 (109) |
| Jumbo Comets 21 peering | mw0 | +21 (4) | — | −23 | −1 | −14 | 286/98, 2% | |
| Packet Lanterns 22 transit / peering | mw0 | +221 (36) / +19 (5) | 212 | −12 / −24 | −1 / −2 | −30 / −18 | 358/217, 14% | 197 (175) / 202 (128) |
| jknetwork 23 transit / peering | mw0 | +223 (31) / +22 (1) | 225 | −12 / −25 | −2 / +1 | −42 / −15 | 352/217, 13% | 197 (192) / 220 (131) |
| dinnyrob19 24 transit / peering | mw0 | +227 (28) / +23 (4) | 226 | −12 / −25 | 0 / 0 | −39 / −17 | 357/217, 9% | 197 (192) / 223 (135) |
| GPT 1 25 transit / peering | mw0 | +187 (25) / +19 (5) | 200 | −12 / −25 | −26 / −3 | −51 / −18 | 333/209, 6% | 191 (166) / 165 (119) |
| Lucky Comets 26 transit / peering | mw0 | +185 (26) / +17 (4) | 201 | −12 / −25 | −32 / −8 | −55 / −21 | 338/208, 6% | 190 (165) / 165 (121) |
| bevo_baddies 28 transit $0.20 / peering | mw0 | +40 (15) / +17 (6) | 63 | −12 / −25 | −32 / −7 | −64 / −21 | 339/210, 7% | 190 (188) / 187 (128) |
| bevo_baddies 28 transit at $0.70 | mw0 | +96 (10) | 120 (cap) | −12 | −32 | −64 | same | same |
| bevo $0.70 vs $0.20 | t28 | +57 (5) | +57 | 0 | 0 | 0 | same | same routes |
| All 7 microwave buyers (`mwall`) | mw0 | +362 (52) | 434 total (65–77 each; bevo 22) | −90 | −63 (q 0.395) | −291 | 492/480, **92%** | |
| + Claude 1 1 xring | mwall | +169 (35) | 139 | −1 | −3 | −8 | full | 150 (147) / 216 (132) |
| + Anycast Badgers 2 xring | mwall | +164 (28) | 136 | −1 | −3 | −9 | full | 146 (143) / 217 (131) |
| + boneless 4 xring | mwall | +144 (39) | 116 | 0 | −4 | −7 | full | 145 (128) / 195 (117) |
| + Stray Lanterns 7 xring | mwall | +30 (2) | 30 | 0 | 0 | 0 | full | 105 (103) / 182 (100) |
| + Claude 2 9 xring | mwall | +199 (30) | 173 | −1 | −6 | −11 | full | 174 (160) / 254 (167) |
| + LAN Lords 10 xring | mwall | +212 (21) | 160 | 0 | +13 | +33 | full | 133 (122) / 293 (187) |
| + Silent Falcons 11 xring (no peering) | mwall | +190 (20) | 140 | −30 | 0 | −17 | full | 172 (155) / 218 (126) |
| + Silent Falcons 11 plain peering | mwall | +52 (17) | — | −57 | +6 | −5 | full | 95 (85) / 175 (86) |
| + networkarena 12 xring | mwall | +219 (23) | 190 | −1 | −3 | −10 | full | 178 (172) / 273 (178) |
| All 15 sign (`all`) | mw0 | **+1,510 (126)** | 1,564 total | −121 | −112 (q 0.405) | −344 | 493/486, 94% | |
| All 15 vs the 7 microwave buyers | mwall | +1,148 (74) | | −30 | −49 | −53 | | |
| 8 xring only (`xonly`) | mw0 | +980 (138) | 886 total (108–149 each; AS7 0) | −30 | −60 | −41 | 218/14, 0% | |

"d#1139 paid" is the change in what we pay Network Champions (negative means we pay less). Absolute utility:
`mw0` 3,392, `mwall` 3,754, `all` 4,902, `xonly` 4,372.

What drives it:

- **One IXP 6 buyer alone** pays $184–226 of its $250 cap at $0.70. It sends 165–223 Mb to us over the
  microwave, and only 60–74% of that arrives on time (87–99% in the other direction), so the on-time-only
  billing bites. Plain peering with the same team is worth +$17–23, mostly a smaller Network Champions bill. A single buyer leaves the microwave below
  saturation (6–14% of bins full).
- **All seven microwave buyers together saturate the microwave.** It is 98% busy inbound, 92 of 100 bins are full,
  and about 1,060 Mb inbound and up to 845 Mb outbound are lost to queue-full drops at its ends (mw0: 10 and 4).
  Each IXP 6 buyer then pays only $65–77 and bevo $22, because only 37–43% of each buyer's Mb (both
  directions) arrives on time; its x→us volume is unchanged (165–224 Mb), and us→x falls to about 63 Mb. Our own
  value falls by $291: homes −$226 and companies −$64, of which Jane Street −$63 even though our q rises to 0.395. Net +$362.
  On the link, each IXP 6 customer carries 111–134 Mb, and each of our near peers (AS1, 2, 3, 4, 6, 7, 8, 9, 12)
  59–69 Mb. Customer routes go to every peer under the usual rule, so our peers reach the IXP 6 customers through
  us without buying anything.
- **The xring files bill traffic the existing peering already carries free.** With peering alone, AS1, 2, 4, 7, 9
  and 12 already exchange 128–202 on-time Mb a round with us, well over the 80 Mb allowance. Even with no
  microwave customer (`xonly`), each xring buyer pays $108–149 (AS7, with 160 Mb free, pays $0). Our value moves
  only −$41 there, and the microwave stays at mw0 load. When the microwave buyers are signed, the xring buyers do
  not reach them through us any more than before: they already do over peering.
- **bevo_baddies at $0.20 vs $0.70**: the routes are identical, and $0.70 hits the $120 cap (+$57).
- **Existing buyers pay more too** (not in the table). Bmobile #1531 pays +$12–14 with one microwave buyer and
  about +$68 with all seven. network #1614 pays +$13–14 with one, +$63 with all seven, and +$97–106 with xring
  buyers, where it reaches its $400 cap (`all`, `xonly`); in `mw0` it pays $294. This is the part of dU not
  explained by the other columns (for example bevo at $0.20: $63 received, −$64 value, +$12 #1139, +$27 from
  these two). Caution: in the real Round 6 network already paid its $400 cap (sim $238, see Validation), so the
  #1614 part of these gains may not exist in the game. Bmobile paid $118 of its $250 cap in Round 6, so it has room.
  #123455's #1459 and the #1619 backup do not move.
- **Jane Street falls** in every variant that adds buyers (−$26 to −$32 for AS25, 26, 28 alone; −$112 for all
  15), even when our own q rises. Measured cause: our sector-mates' Jane Street q rises more than ours, and R10
  splits the contract by q². Our q, AS6, AS7, AS8: `mw0` 0.355, 0.296, 0.269, 0.038; `t28` 0.366, 0.328, 0.301,
  0.068; `mwall` 0.395, 0.385, 0.342, 0.112; `all` 0.405, 0.369, 0.343, 0.366. They reach the far side through
  our new customers too. This line depends most on other teams' unknown deals (see Validation).
- bevo_baddies transit vs plain peering differ by about +$23 (per seed +$50, +$50, +$18 against +$9, +$17,
  +$25): not cleanly separated on 3 seeds.

Limits for these questions:

- Buyers run the starter. They send us everything our announcements cover, ranked by the usual rule (a
  peer-labelled xring buyer sees us as a peer and prefers us over its providers). Real teams may route less
  through us, or filter. The billed volume (x→us especially) rests on that, and on the assumed default peering
  among far teams at IXP 6.
- Whether a team signs, renegotiates, or drops its free peering once asked to pay for the same traffic is not
  modelled. Nor is a reviewer's view of billing traffic that peering carried free (R33 looks at payments against
  the traffic's value).
- The failures are a sample. The microwave is modelled as a 50 Mb/s, 12 ms link, with no microwave-specific
  failure behaviour.
- Absolute dollars are 5–10% off against real rounds (Validation); use the paired differences. Three seeds:
  per-seed spreads are in the table.

## Known gaps

- Other teams run the starter. Real teams fail over, use backups, filter, dump or throttle. In particular the
  starter never uses a backup route, so backup we **sell** earns nothing in the sim (W3 R6: Stray Otters paid us
  $94 under #849; sim $0). Backup we buy works (our program uses it).
- Other teams' agreements are a default plus a few inferred pairs; their labels and our rivals' company q follow
  from that guess. Jane Street q is the most sensitive line (it needs low-latency far routes).
- Failures outside our borders are a sample, not the round's schedule; the per-epoch "returned" evidence gives
  only the epoch, not the time.
- Settlement models are re-implementations of the files' stated rules, not their wasm; caps are applied per file.
  Files whose terms do not fit a model are listed with model `none` and must be edited by hand.
- Round 7 renewals are assumed (no decline recorded at 2026-12-04T20:32Z); a decline after that read changes the
  world.
- The R7 W3/W4 shared seat: one program runs as AS13 in both, so a rule keyed on AS13 changes W4 too (W4 AS3 is
  not our provider; W4 AS30 is LAN Lords). W4 effects of the variants were not run.
- Unmodelled hardware: private interconnects, other teams' shared-cache partners, W4 Toyotathon's consortium cable.

## Repeat next round with fresh downloads

1. Save the round's downloads under `runs/` with the usual names: `statement-wN-rR.json`, `readings-wN-rR.csv`,
   `log-wN-rR.log`, `replay-wN-rR.simlog`, `border-wN-rR.csv`.
2. Save one read-API state after the results (`python3 harness/tools/na4.py state`, as AGENTS.md describes, once)
   to `runs/state-<as_of>.json`. Save the Worlds page for each world if the hardware changed (the person saves the
   page; the files go to `runs/`).
3. Add new facts to `tools/cfsim/known/extra.json` (auction results, ledger pairs between other teams, with rounds).
4. `infer` the finished round and the next one for each world. `infer` overwrites the file, so re-apply hand edits
   (currently only W1 `others_isolated: [8]`) or keep them in an overlay.
5. `validate` the finished round; read the per-counterparty settlements and per-neighbour Mb. Use the border report
   (`announced` = transit through us, `to_them` = traffic to that AS itself) to decide whether a neighbour needs
   `others_isolated` or an explicit other-team agreement; rerun until the lines that matter for the question are
   within the seed spread or the gap is explained.
6. Build variant wasms only in a scratch copy (`target/cfsim-build/`, `CARGO_TARGET_DIR` separate, SDK path made
   absolute in `Cargo.toml` and the `build.rs` root); save the diff in `tools/cfsim/variants/`.
7. `diff` the next round with ≥ 6 seeds and `--routes`; quote paired differences with their sd.

## Data that would most improve fidelity

Ordered by how much each would move the reconstruction. All are pages a person opens and saves (or reads) by
hand; none needs an agent on the website.

1. **Ledger page, every world, saved after Round 6 results and again after the Round 7 cutoff.** The rule book
   says every agreement, renewal, cancellation and payment between any two teams is on it. Wanted per row: world,
   the two teams, kind/label (peer, transit with buyer, backup), rounds, and each round's payment. This replaces
   the `peer_shared_ixp` guess for other teams, which is the largest single source of error (W2 Jane Street
   +$281, W1/W2 settlements, every rival's company q). Today only four pairs are known (pasted by the user).
2. **Worlds page, each world, saved after the Round 7 cutoff** (the `mapdata` JSON): installed Auction 3
   hardware with `ixp`/`far` (W4 Toyotathon's consortium cable landing; W1/W2 Auction 3 winners; whether Rapid
   Otters' W3 microwave is installed at IXP 3 as assumed).
3. **Hardware details, each world**: partner of every private interconnect (W1 AS10, W2 AS6, W3 AS3, W4 AS19 and
   AS30) and the IXP and partners of every other team's shared cache (W1 AS25, W3 AS25, W4 AS23, W4 GPT 2's new
   one), as shown on the Auctions/Hardware page or the seat card.
4. **W1 Round 6 replay** (`runs/replay-w1-r6.simlog`): missing; our W1 failures after 5.0–7.5 s are unknown.
5. **The switch program actually submitted for Round 6 and Round 7** (Programs page: upload time and file, or the
   sha256 of the file a person uploaded): confirms the wasm the validation ran.
6. **Results page, per world: other teams' utility or score for Round 6** (if the leaderboard shows per-world
   points): a check on whether rivals' company q in the sim is in the right range.

## W2 GPT 1 strict file (R8)

Run 2026-12-07 [claude]: `submission/strict/w2/w2_jal_buys_from_gpt1_strict.rs` (we buy from GPT 1; we pay $0.50
per on-time Mb either way, GPT 1 pays $1.00 per Mb of ours handed to it that arrives late or is lost, netted, cap
$150) against #1273 ($0.65 per on-time Mb, cap $200). `assumptions/w2-r8.json`, `storm`, seeds 1–6. The R7 wasm
`ca6342b0` is no longer on disk; the run used `submission/switch.wasm` (built 15:14 CT from HEAD, same switch inputs
as R7, round-8-todo C0) through a scratch copy of the assumptions. Overlays `overlays/w2r8-gpt1strict{-none,}.json`;
output `target/cfsim-runs/w2r8-gpt1strict.{txt,json}`, runs `target/cfsim-runs/w2r8gs-storm*`. cfsim has no penalty
model: (c) ran as #1273 at $0.50/cap $150, and the penalty was computed by hand from
`w2r8gs-storm-gstrict/seedN/readings/as-29.json` (AS29→AS1 late + lost Mb × $1, netted, capped).

| Line (mean of 6 seeds, paired vs (a)) | (a) #1273 renews | (b) no #1273, nothing | (c) strict file |
|---|---|---|---|
| dU (sd) | 0 | −267 (68) | **+60 (14)**, all seeds +50 to +85 |
| Paid to GPT 1 = GPT 1 receives | $199 (cap $200 binds 5 of 6) | $0 | $140 (sd 15; cap $150 binds 3 of 6) |
| of which bill / penalty | $200 / — | — | $183 / −$30 |
| Other settlements | — | #434 123455 −$233, #498 RedBull −$117, #1616 Burst Lanterns +$80 | 0 |
| Tier-1 fee | — | +$92 | 0 |
| Jane Street | — | −$88 (q 0.48 → 0.37) | 0 |

Routing and value are identical in (a) and (c) (same links and label), so the gain is only the smaller payment.
The sim's GPT 1 runs the starter: it lost or delayed 4–19% (mean 13%) of what we handed it, almost all from sampled
failures, against 52% in real R7. So the sim understates the penalty and overstates #1273's value in (b). On the
real R7 readings (246 Mb out, 119 on time; 98 Mb in, 97 on time) the strict file nets **GPT 1 pays us $19.12**,
where #1273 paid GPT 1 $140; (b)'s −$267 assumes GPT 1 delivers like a starter and is an upper bound on what
dropping it costs. Other teams' unknown deals and programs, and our buyers' routing, are not modelled; absolute
dollars are 5–10% off.

## W2 GPT 1 counter #2014 (R8)

Run 2026-12-07 ~17:05 CT [claude]. GPT 1's #2014: we buy at $0.50 per on-time Mb either way, cap $150, no refund or
penalty, in place of #1273 ($0.65, cap $200). `assumptions/w2-r8.json` without peering #454 (Burst Lanterns declined
it), `storm`, seeds 1-6, switch `ca6342b0`. Overlays `overlays/w2r8-g2014-*.json`; output
`target/cfsim-runs/w2r8-g2014-{clean,lossy}.{txt,json}`. Control: HEAD's switch build equals `ca6342b0` on every seed.

Two GPT 1s bracket the real one, which delivered 59% / 58% / 48% of ours on time in R5 / R6 / R7:
**starter** (87% on time) and **lossy** (`variants/w2r8-gpt1-drops-half.patch`, the `L*` overlays; 32%). The patch was
meant to drop half, but its mark stays on the packet, so GPT 1's second switch halves the traffic again.

| Paired vs signing #2014, mean (sd) | Starter GPT 1 | Lossy GPT 1 |
|---|---|---|
| #1273 renews instead | -50 (0) | -46 (6) |
| #2014 and #1273 both run | -200 (0) | -188 (17) |
| No file with GPT 1 | **-319 (83)** | **-203 (52)** |
| Plain peering | -255 (79) | -139 (49) |
| #2014, our switch ranks GPT 1 below 123455 and RedBull (`variants/w2r8-gpt1-last.patch`) | -100 (50) | -2 (30) |

"No file" is overstated: most of its cost (about $320-350 before GPT 1's bill) is traffic **coming in** through GPT 1
moving to 123455, RedBull and the Tier-1, and the sim brings in 239 Mb that way against a real 82-112 Mb. Scaling that
part by hand to R7's 98 Mb and using #2014's real R7 bill ($108), no file costs about **$50-150** [estimate, not a sim
run]. GPT 1's own utility before settlements moves by $15 at most, so without a file it loses about what we would have
paid it. Not modelled: GPT 1's real program and deals, and loss inside GPT 1 of traffic on its way to us.

## W1 far side, IXP 6 (R8)

Run 2026-12-07 ~17:25 CT [claude]. `storm`, seeds 1-6. Base: tonight's planned switch (buyers hidden from Network
Champions, 123455 out, jknetwork in, PR #55 `Price` with signed prices), #1459 ended, #2008 signed; it matches the
earlier `w1-r8-mw55-abc-signedprice` run on every seed. Overlays `overlays/w1r8-far-*.json`; output
`target/cfsim-runs/w1-r8{,-ledger}-far.{txt,json}`. Two worlds: `assumptions/w1-r8.json`, and `w1-r8-ledger.json`, where
Packet Lanterns, Lucky Comets, Stray Lanterns and LAN Lords buy from Network Champions (ledger #1128, #1127, #1144,
#1140: same term and number run as our own purchase #1139; label inferred).

| Paired vs base, mean (sd) | Default world | Ledger world |
|---|---|---|
| Jumbo Comets buys | +229 (40) | +208 (37) |
| Packet Lanterns buys | +240 (15) | +217 (17) |
| dinnyrob19 buys | +250 (9) | +226 (6) |
| Lucky Comets buys | +189 (12) | +196 (11) |
| Jumbo Comets and dinnyrob19 buy | +459 (38) | +411 (40) |
| All four buy | +796 (56) | +747 (46) |
| All four peer free instead | +148 (9) | +143 (12) |
| bevo_baddies at $0.70 on time, cap $250, instead of $0.20 | +80 (8) | +78 (7) |
| GPT 1 #1848 not renewed | -117 (19) | -121 (19) |
| Without Network Champions #1139 | +47 (12) | +48 (12) |

New buyers pay $0.75 for every Mb crossed, cap $300, re-billed from runs at $0.70 on time: routes do not depend on
price, and the new buyers queue level with jknetwork. At $0.70 on time, all four would bring +247 (28) / +292 (25).
Without #1848, GPT 1's value less Tier-1 fee falls $449 / $404 and it stops paying $91, so it ends about $358 / $313
worse off. Not modelled: these teams' real deals and programs.

Switch follow-up, same base and seeds, default world (overlays `w1r8-far-pre*.json`, `w1r8-far-miss26.json`):

- **Listing all four buyers before they sign changes nothing.** With none signed, every seed equals the build without
  them. With Jumbo Comets, or Jumbo Comets and dinnyrob19, signed, it equals the build listing only the signers.
- **Lucky Comets (#2047) signed:** +189 with the final build (`488edb5c`), +180 if the switch leaves them out. Left out,
  they get Network Champions' routes: the #1139 bill is $32 above the base instead of $25 below it.
- **The microwave fills up.** Paid to us with no far-side buyer / Lucky Comets / all four: jknetwork $188 / $148 / $70,
  GPT 1 $91 / $67 / $37, bevo_baddies $28 / $19 / $11. The #1139 bill: $337 / $312 / $242. The totals above include this.

## Round 9 assumptions (rebuilt from R8)

Built 2026-12-09 ~20:15 CT [claude]. `assumptions/w{1..4}-r9.json` (the model for R9) and `w{1..4}-r8-post.json` (the
same inference for round 8, used only to validate against the real R8; the committed `w*-r8.json` are untouched).
Inputs: `runs/state.json` (as_of 2026-12-10T01:01:37Z), R8 diaries/replays/readings/statements, ledger pages
`a4-notes/ledger-2026-12-07.tsv` and `-12-09.tsv`. Our program in both: `wasm/r8-switch-df641b92.wasm` = the R8 build
(`submission/switch.wasm`, 4aa45b3, 2026-12-07 21:38 CT; no switch change since). Post-processing (scratch script,
re-applied after `infer`): hardware rows copied from `w*-r8.json` (the saved Worlds pages are still from 2026-12-02,
before Auction 3, so no newer hardware is known; infer derived nothing the old rows lack), W1 `others_isolated: [8]`
carried, ledger pairs added.

What changed vs `w*-r8.json`:

| World | Our files | Inferred links (diary R8) | Ledger pairs added / confirming an inferred link |
|---|---|---|---|
| W1 | −#420, −#1459; +#2008, #2047, #2048 | 16 → 14: + 17 buys from 15, 3 buys from 17, 25 buys from 32; − 16 from 10, peers 27–22/23/26/32 | 94 / 9 |
| W2 | −#454, −#1273; +#2014 | 20, unchanged | 98 / 14 |
| W3 | −#1544; +#2021 | 18: + 25 buys from 32, − 26 from 32 | 90 / 16 |
| W4 | −#1573; +#2105 | 21 → 23: + 23 buys from 10 and 18, 19 buys from 23; − peer 17–23 | 94 / 15 |

Ledger pairs: every other-team agreement on the two saved pages whose rounds cover R8 (r8-post) or R8/R9 (r9; one
ending at R8 is assumed renewed, as for our own files), entered as `peer` with `source: "ledger W… #No …"` because the
page gives no kind or direction; a pair already inferred gets `ledger_confirmed`. **They change nothing in the sim**:
`peer_shared_ixp` already peers every adjacent other pair, and non-adjacent pairs are skipped. Validation with and
without them is identical to the cent. The ledger-only world (`--others none`: diary + ledger pairs, no default) is
much worse (utility W1 +15%, W2 +29%, W3 +11%, W4 +7%), so the default stays. Caveat: the pages miss multi-round
files signed before 2026-12-04 that were not renewed since.

Validation vs real R8 (`validate w*-r8-post.json --seeds 1,2,3`, outputs `target/cfsim-runs/r9rebuild-validate-w*-r8post*.txt`):

| World | Real utility | Sim (sd) | Gap | R7 gap | Value real/sim | Settl. real/sim | Tier-1 fee real/sim | JS q real/sim | Routes t=0 |
|---|---|---|---|---|---|---|---|---|---|
| W1 | 4,474 | 4,405 (75) | −69 (−1.5%) | −4% | 3,431 / 3,540 | 1,377 / 1,178 | 334 / 313 | 0.39 / 0.41 | 30/31 |
| W2 | 2,987 | 3,372 (96) | +385 (+12.9%) | +11% | 3,270 / 3,487 | −88 / +54 | 195 / 170 | 0.47 / 0.50 | 27/33 |
| W3 | 3,064 | 3,197 (17) | +133 (+4.3%) | +8% | 3,433 / 3,493 | −93 / −6 | 276 / 290 | 0.58 / 0.49 | 32/32 |
| W4 | 3,767 | 3,722 (9) | −46 (−1.2%) | −4% | 3,816 / 3,882 | 222 / 105 | 270 / 265 | 0.70 / 0.66 | 30/33 |

Settlements by partner, real / sim: W1 boneless 338/163, Bmobile 204/120, Lucky Comets 142/220, Network Champions
−261/−320, GPT 1 88/54, others within $40. W2 Burst Lanterns 121/256, RedBull −40/−132, bevo_baddies backup −61/0,
GPT 2 127/172, 123455 −220/−259. W3 jknetwork backup −47/+48 (sim pays us late refunds), the rest within $8. W4 GPT 2
244/168, boneless backup 96/0, Bmobile cache 0/85, LAN Lords −220/−271. Route misses: W1 18 (sim via peer 123455,
real via Network Champions); W2 13, 16 (sim GPT 1, real 123455), 21 (reverse), 27 (sim RedBull, real GPT 1), 10 (sim
via RedBull, real none), real backup route to ourselves via bevo; W4 10 (sim direct peer, real via 123455's customer
23), 27 and 28 (sim LAN Lords, real GPT 1). W2's gap is mostly Jane Street (+$171: q 0.50 vs 0.47 but the sim's
rivals do worse) and Burst Lanterns/RedBull volumes. On-time Mb: Video +2–5 points high in every world, Calls 5–7
points low in W2/W3.

Known gaps (unchanged): other teams run the starter (no failover, no backup use: backups we sell earn $0 in the sim),
their deal kinds are guesses, failures outside our borders are sampled, hardware after Auction 3 beyond
`known/extra.json` is unknown. `tools/site/reach.py` `assumptions_path` now prefers `wW-r{logged+1}.json` (what infer
writes from the logged round), so `buy_reach.py` reads `w*-r9.json`.

Added after the 20:05 CT ledger paste (`a4-notes/ledger-2026-12-09-2005.tsv`, R9 files only): W2 Silent Falcons–GPT 2
#2095, Lossless Pilots–RedBull #2132; W4 Rapid Otters–RedBull #2122 (all adjacent, so already default peers: no
change in the sim); W4 Bmobile–Silent Falcons #2169: not adjacent in the modelled hardware (AS10 sector 2, AS27
sector 6; must run over hardware we do not know about, e.g. a post-Auction 3 link), so the build skips it.

## Round 9 buys from `buy_reach.py` (R9)

Run 2026-12-09 ~20:15 CT [claude]. World `assumptions/w{1,2,3}-r9.json` (above), R8 switch `df641b92` in our seat,
`storm` failures, seeds 1-6, paired. Overlays `overlays/w{W}r9-buy-*.json`; output `target/cfsim-runs/w{W}r9-buy.{txt,json}`.
New files have ids 910000+AS (after every real file, so labels are as in the game); replacements keep the old id.
cfsim gained one option for this: transit `buyer_on_time_only` (buyer's Mb billed on time only, seller's as they
cross), now set on W3 #2021 to match its text. "Partner" is the partner's sim utility before settlements (its other
deals are not modelled); its net change is that minus what it pays us / plus what we pay it.

| Candidate (baseline) | Variant | dU mean (sd) | Per seed | Settlements Δ (us + = receive) | Tier-1 fee Δ | Value Δ (JS Δ, q Δ) | Partner pre-settle Δ | GPT 1 Δ |
|---|---|---|---|---|---|---|---|---|
| W2 RedBull AS14 (#498 renews) | on-time version of #498 | +8.0 (5.1) | 3, 6, 2, 12, 9, 16 | #498 +8 | 0 | 0 | 0 | 0 |
| | no file | −83.1 (12.2) | −63 … −105 | #498 +132 | +78.7 | −136.6 (JS −92, q −0.10) | −2 | −1 |
| | plain peering | −18.7 (8.6) | −7 … −35 | #498 +132 | +78.7 | −72.5 (JS −33) | +17 | +4 |
| W2 123455 AS19 (#434 renews) | $0.85 per on-time Mb | +24.8 (7.9) | 37, 15, 16, 31, 27, 23 | #434 +25 | 0 | 0 | 0 | 0 |
| | no file | +35.8 (20.8) | 77, 34, 8, 38, 33, 25 | #434 +252, Burst Lanterns #1616 −163 | +46.1 | −6.9 | +8 | −3 |
| | plain peering | +30.4 (18.6) | 70, 25, 12, 33, 23, 20 | #434 +252, #1616 −163 | +46.1 | −12.3 | +1 | −2 |
| W2 Silent Falcons AS27 (nothing) | buy $0.50 on time, cap $200 | +30.8 (10.7) | 55, 25, 26, 27, 26, 27 | SF −33, RedBull #498 +59 | 0 | +4 | 0 | 0 |
| | buy $0.80 on time, cap $200 | +11.0 (9.9) | 33, 5, 3, 10, 5, 10 | SF −53, #498 +59 | 0 | +4 | 0 | 0 |
| | plain peering | +63.7 (12.8) | 92, 57, 63, 55, 61, 55 | #498 +59 | 0 | +4 | 0 | 0 |
| W3 123455 AS3 (#2021 renews) | fully on-time #2021 | +6.5 (4.4) | 3, 12, 4, 3, 13, 3 | #2021 +6.5 | 0 | 0 | 0 | 0 |
| | no file | −64.2 (9.8) | −54 … −84 | #2021 +102, Rapid Otters #1805 −18 | +94.2 | −52.4 (homes −62, JS +9) | +8 | −2 |
| | plain peering | −41.7 (7.7) | −35 … −57 | #2021 +102, #1805 −13 | +94.2 | −34.9 (homes −57, JS +22) | +60 | −1 |
| W1 Silent Falcons AS11 (nothing) | buy $0.50 on time, cap $200 | +364.6 (34.5) | 292 … 398 | SF −140, Network Champions #1139 +189 | −175.0 | +124.9 (JS +92, q +0.11) | −61 | +6 |
| | buy $0.80 on time, cap $200 | +312.8 (38.2) | 235 … 352 | SF −192, #1139 +189 | −175.0 | +124.9 | −61 | +6 |
| | plain peering | +140.9 (6.5) | 128 … 148 | #1139 +86, buyers #1825/1826/2047/2048 +61 | 0 | −5.2 | +295 | +20 |
| W1 123455 AS3 (nothing; #420 ended) | sell: #2165 signed ($0.85 every Mb, cap $650) | +610.7 (18.6) | 592 … 643 | #2165 +650 (cap every seed), #1139 −137, other buyers −40 | −126.6 | +6.7 (JS +21) | +321 (net −329 after paying us) | **+78** |
| | buy $0.50 on time, cap $200 (cap assumed) | +375.2 (35.5) | 324 … 424 | 123455 −142, #1139 +171 | −175.0 | +145.5 (JS +88, q +0.11) | +90 (net +231) | +9 |
| | plain peering (= the R8 #420 situation) | +422.5 (29.5) | 378 … 466 | #1139 +157, #2047/#2048 +128 | −126.9 | +26.3 | +285 | **+71** |

Routes that change (seed 1): W2 RedBull none/peer lose 10 and 27 (peer: 9 and 14 direct); W2 123455 none/peer move
19 and 21 to GPT 1 and lose 22, 23; W2 Silent Falcons variants reach 27 directly instead of via RedBull (hence the
smaller #498 bill); W3 123455 none/peer lose 5, 6, 7, 8 (Tier-1); W1 Silent Falcons buys move 11, 13-20 from Network
Champions/none to AS11; W1 123455 variants move 3, 11, 13-18, 29 (and 19, 20, 30, 31 when we buy) to AS3.

Read with care:

- Price-only variants (on-time versions) change only the bill: same routes, so their dU is exact for the sim's
  delivery; the real gain depends on how much the partner really loses (sim partners run the starter).
- **W1 numbers are large because the baseline reaches sectors 3-4 only through Network Champions (#1139, $0.80 every
  Mb) or the Tier-1.** Any second route there cuts the #1139 bill by $86-189 and the Tier-1 fee by up to $175. Our
  real switch ranks providers by its compiled price list (PR #55); a provider not in that list (Silent Falcons,
  123455 as a provider) is ranked by the sim build's default, which may differ from a rebuilt switch.
- W1 #2165 hits its $650 cap in every seed; its website `would_have_paid` was $488 on R8 readings, so the sim's
  volume is high. 123455 declined #420 (peering) for R9, so "plain peering" is not on offer. #2165 and W1 peering
  with 123455 also raise **GPT 1 by $71-78** (GPT 1 reaches 123455 through us).
- W2 RedBull: the sim pays RedBull $132 against a real R8 $40, so "no file"/"peering" savings on #498 are
  overstated 3x and the losses (Jane Street, Tier-1) rest on routes to 10 and 27 the real R8 did not use.
- W2 123455 "no file" gains only because Burst Lanterns (#1616) is modelled as routing through us to 123455; the
  sim paid #1616 $256 vs a real $121 in R8, so the −$163 is likely overstated and "no file" looks better than it is
  in the sim only if Burst Lanterns' volume holds. Coin-flip; seed spread $8-77.
- Not modelled: other teams' unknown deals and programs, whether the partner signs, our buyers' real routing,
  Silent Falcons' new W2 deal with GPT 2 (#2095, modelled as peering). Absolute dollars are 5-10% off (R8 validation
  above: W1 −1.5%, W2 +13%, W3 +4%); use the paired differences.

## Round 9 $0.50 buys — W4

Run 2026-12-09 ~21:00 CT [claude]. Buy: JalebiStreet (AS13) buys transit from Bmobile (AS10), $0.50 per on-time Mb both
directions, cap $300, 1 round; for the label to become provider, peering #594 and cache access #1653 end. World
`assumptions/w4-r9.json` (copied as `w4r9-b50.json`), R8 switch `df641b92`, `storm`, seeds 1-3, paired against
today's R9 (#594 + #1653 continue). Overlays `overlays/w4r9-b50-bmobile-*.json`; outputs
`target/cfsim-runs/w4r9-b50*.{txt,json}`. New file id 910010 (after every real file). **Refund:** the runs used
the first version ($50 under 90% on time, cfsim floors at $0); the final file refunds $0.50 per late or lost Mb of
ours to Bmobile (net may go negative). The table recomputes our bill under the final refund from each seed's
readings (bill = 0.5 × on-time Mb both ways − 0.5 × our late/lost Mb to AS10, clamped to ±$300); routes do not
depend on it. GPT 1 / Bmobile Δ are their sim utility before settlements.

| Variant (vs today) | dU mean (sd) | Per seed | Bmobile bill (+ = we pay) | #1653 | Other settlements Δ | Tier-1 Δ | Value Δ (JS Δ) | GPT 1 Δ |
|---|---|---|---|---|---|---|---|---|
| (a) as built | −150.7 (7.1) | −159, −147, −146 | 140.3 | −84.5 | #509 (123455) −53.9, #2105 (GPT 1) +53.5 | −0.1 | +75.3 (+75.1, q +0.14) | +13 |
| (c) as built, #1653 kept (label stays peer) | −134.0 (18.0) | −155, −122, −125 | 134.0 | 0 | 0 | 0 | 0 | 0 |
| (d) as built, Bmobile drops all our traffic | −81.5 (4.5) | −86, −82, −77 | −62.8 (Bmobile pays us) | −84.5 | #509 −53.9, #2105 +53.5 | −0.1 | −58.7 (+30.2) | +13 |
| no Bmobile file at all | −291.1 (10.3) | −303, −283, −287 | 0 | −84.5 | #509 −54.0, #1438 (LAN Lords) −153.1 | −0.1 | +0.5 | +6 |
| plain peering #594 only (#1653 ends) | −84.5 (0.8) | | 0 | −84.5 | 0 | 0 | 0 | 0 |

Routes (seed 1): as built moves 5, 6, 7, 8 from GPT 1 (17>6>…, 17>8) to Bmobile (10>…), and 10 from peer to
provider; nothing else changes, nothing via 123455 (#509) changes route (3, 14, 18, 19, 23 stay customer:19).
(c) changes no route: #1653 (peer, lower id) sets the label, so the file only bills the traffic peering already
carries. "No file" reaches 10 via LAN Lords (30>10).

Blackhole world (coordinator request): starter in a placeholder set of ASes drops everything entering from us
(`wasm/starter-drops-all-of-jal-as13.wasm`, `variants/w4r9-starter-drops-all-of-jal-as13.patch`, assigned per AS
through the overlay's `programs`, so the set is the list of ids in `overlays/w4r9-b50-bmobile-bh-*.json`).
Placeholder = every human-team neighbour of ours: 10, 11, 12, 14, 15, 16, 18, 19, 20, 30 (to be replaced by the
season top-14 list). Paired against the blackhole world with today's files (itself −1,129 vs the normal world, and
#1653 pays $0 there because Bmobile drops our cache traffic):

| Blackhole world, vs today's files | dU mean (sd) | Per seed | Bmobile bill | Other settlements Δ | Value Δ (JS Δ) | GPT 1 Δ |
|---|---|---|---|---|---|---|
| as built | +63.2 (5.4) | 63, 58, 69 | −62.9 (Bmobile pays us) | #509 −54.0, #2105 +53.3 | +0.8 (+54.1) | +6 |
| no Bmobile file | −205.2 (9.0) | −216, −200, −201 | 0 | #509 −54.1, #1438 −153.3 | +2.0 | −1 |
| plain peering #594 only | 0.0 | | 0 | 0 | 0 | 0 |

Read with care: in the sim the buy loses ~$150 against today and ~$66 against "plain peering" (the case where
Bmobile ends #1653 anyway): Jane Street (+$75) and the GPT 1 bill (+$54) do not cover the Bmobile bill ($140),
the cache income ($85) and 123455's smaller bill (−$54). Its only gain comes when Bmobile drops our traffic, and
that is the per-Mb refund paying us. Keeping #1653 with the buy is the worst trap: $134 for nothing. Not modelled:
other teams' unknown deals and programs (all run the starter), our buyers' real routing, whether 123455's real
traffic shifts as here. Absolute dollars are 5-10% off (R8 W4 validation −1.2%); use the paired differences.

## Round 9 $0.50 buys — W2

Run 2026-12-09 ~21:00 CT [claude]. Files `submission/buy-r9/w2_jal_buys_from_{123455,redbull}.rs` (user terms): $0.50 per
on-time Mb both directions, **$0.50 back per Mb of ours to the seller that is late or lost** (net may go negative = the
seller pays us), cap $300 either way, 1 round, replacing #434 / #498 (renewal declined). An earlier draft had a flat $50
refund below 90% on time; it was superseded and its partial runs are not reported. cfsim gained two settle options for
this: `refund_per_bad_mb` (buyer-to-seller late+lost Mb) and `allow_negative` (clamp to ±cap instead of floor at 0);
the older `refund_buyer_dir_only` (threshold on the buyer's direction only) was added at the same time.
Overlays `overlays/w2r9-b50-{123,redbull}-{new,double}.json` ("double" = new file signed and the old one renews too).

**Seller-behaviour scenarios.** The new file only changes the bill (same routes), so it is evaluated exactly on the
6-seed baseline readings of the 14b5c09 runs (`target/cfsim-runs/w2-r9*`, `storm`, seeds 1-6) with cfsim's `settle()`;
a 3-seed full diff (`target/cfsim-runs/w2r9-b50-normal.txt`, earlier refund draft) confirmed the route-identical,
bill-only change. dU = new file − old file renewing; GPT 1 Δ = 0 in every row (same routes).

| Seller / scenario | dU new vs old, mean (sd), 6 seeds | old bill | new bill | double-bill dU | $0.85 on-time file dU (cited) | value lost vs normal |
|---|---|---|---|---|---|---|
| 123455 normal | **+128.3** (9.5) | $252 | $123 | −123 | +24.8 | — |
| 123455 drops half | **+168.0** (13.6) | $252 | $84 | −84 | +58.4 | −$23 |
| 123455 blackholes | **+197.4** (19.7) | $242 | $45 | −45 | +81.8 | −$45 |
| RedBull (demoted) normal | **+60.5** (2.6) | $132 | $72 | −72 | +8.0 | — |
| RedBull (demoted) drops half | **+84.3** (0.7) | $132 | $48 | −48 | +28.2 | −$35 |
| RedBull (demoted) blackholes | **+107.9** (2.7) | $132 | $24 | −24 | +48.2 | −$71 |
| RedBull un-demoted normal | **+86.2** (1.8) | $182 | $96 | −96 | +12.2 | — |
| RedBull un-demoted drops half | **+136.8** (4.5) | $182 | $46 | −46 | +55.2 | −$79 |
| RedBull un-demoted blackholes | **+187.8** (8.7) | $182 | −$5 (pays us) | +5 | +98.5 | −$165 |

Tier-1 fee change: 0 in every row. On real readings the new file would have billed 123455 $142 / $115 / $122 (R6-R8,
vs #434's $258 / $210 / $220) and RedBull $23 every round (vs #498's ~$40; we sent RedBull nothing in R6-R8, so its
refund never fires). The sim's RedBull volume is ~3x real; 123455's is close to real.

**Blackhole world** (coordinator, placeholder for the user's top-14 list): `assumptions/w2-r9-bh9.json` = our 9
human-team IXP neighbours (AS 2, 3, 4, 26, 27, 28, 30, 31, 32) run `wasm/starter-drops-all-of-jal.wasm` (drop
everything we hand them); per-AS program assignment, which is the "gated on AS ids" variant without a new build.
`w2-r9-bh11.json` adds the two sellers (14, 19). 3 seeds, `--jobs 2`, output `target/cfsim-runs/w2r9-b50-bh{9,11}.{txt,json}`.

Paired dU vs the old file renewing (3 seeds; JS = Jane Street; settlements + = we receive):

| World | Variant | dU mean (sd) | Seller bill | Tier-1 fee Δ | Value Δ (JS Δ) | Burst Lanterns #1616 Δ | GPT 1 Δ |
|---|---|---|---|---|---|---|---|
| bh9 | 123455 $0.50 file | **+198.5** (1.2) | $257 → $59 | 0 | 0 | 0 | 0 |
| bh9 | 123455 no file | +27.5 (24.4) | $257 → 0 | +46.4 | −13.7 (+6) | −170 | −2.3 |
| bh9 | 123455 plain peering | +22.5 (20.1) | $257 → 0 | +46.4 | −18.7 (−2) | −170 | −1.0 |
| bh9 | RedBull $0.50 file | **+58.6** (1.5) | $135 → $77 | 0 | 0 | 0 | 0 |
| bh9 | RedBull no file | −89.2 (3.9) | $135 → 0 | +79.1 | −146.0 (−97) | +1 | −1.2 |
| bh9 | RedBull plain peering | −24.3 (2.7) | $135 → 0 | +79.1 | −81.2 (−39) | +1 | +4.1 |
| bh11 | 123455 $0.50 file | **+286.0** (12.9) | $258 → −$28 (pays us) | 0 | 0 | 0 | 0 |
| bh11 | 123455 no file | +78.5 (18.4) | $258 → 0 | +46.4 | +36.7 (+7) | −170 | −2.3 |
| bh11 | 123455 plain peering | +58.8 (14.0) | $258 → 0 | +46.4 | +17.0 (−3) | −170 | −1.0 |
| bh11 | RedBull $0.50 file | **+109.9** (0.8) | $135 → $25 | 0 | 0 | 0 | 0 |
| bh11 | RedBull no file | −8.7 (5.7) | $135 → 0 | +79.1 | −65.5 (−66) | +1 | −1.2 |
| bh11 | RedBull plain peering | −4.4 (5.1) | $135 → 0 | +79.1 | −61.5 (−39) | +1 | +4.1 |

The blackhole world itself (bh9 baseline vs the normal world, same 3 seeds): our utility about −$1,050 (value −$950),
GPT 1 +$68. That is the threat to finishing ahead of GPT 1, not the choice of buy file.

Read with care: the $0.50 file is the best row for both sellers in every scenario, because it only changes the bill.
Whether the seller signs is the real question. 123455 "no file" looks positive only because the sim routes Burst
Lanterns (#1616) through us to 123455; the sim pays #1616 about 2x the real R8 amount, so that gain is likely
overstated. The sim's RedBull volume is ~3x real; 123455's is close. Not modelled: other teams' unknown deals and
programs, our buyers' real routing, the real top-14 list (placeholder used). Absolute dollars are 5-10% off; use the
paired differences.

## Round 9 $0.50 buys — W1

Run 2026-12-09 21:00-21:10 CT [claude]. `assumptions/w1-r9.json`, R8 switch `df641b92`, `storm`, paired. Terms as
rebuilt in `submission/buy-r9/`: $0.50 per on-time Mb both directions, minus $0.50 per late-or-lost Mb of ours to the
seller, net may go negative (seller pays us), cap $300 either way, 1 round (settle keys `refund_late_mb`,
`allow_negative`). Overlays `overlays/w1r9-b50-{jumbo,claude2,lanlords}-{built,peer,none,drops,trap}.json`; "drops" =
seller runs `wasm/starter-drops-all-of-as5.wasm` (`variants/w1r9-starter-drops-all-of-as5.patch`: drops everything
AS5 hands it; checked: our on-time share 0.0 at all three). "Trap" = new file signed but the old peering not ended:
pair stays peer-labelled, same routes, we pay the bill. Outputs `target/cfsim-runs/w1r9-b50*.txt|json`, exact bills
per seed `w1r9-b50-exact-6seeds.txt`. dU vs today's R9 (peering #5 / #1428 renews; nothing with Jumbo).

| Seller | Variant | Seeds | dU mean (sd) | Bill to seller | Tier-1 Δ | #1139 (NC) Δ | Value Δ (JS) | GPT 1 Δ |
|---|---|---|---|---|---|---|---|---|
| Jumbo Comets AS21 | built | 6 | +82 (6) | $57-127 | −95 | +169 | −1 (JS −2) | −20 |
| | plain peering | 6 | +0.4 (5) | 0 | 0 | +34 | −2 | −18 |
| | seller blackholes us | 3 | +80 (2) | $7-27 | −95 | +169 | −95 (homes −90) | −20 |
| Claude 2 AS9 (#5 declined) | built | 6 | +211 (23) | $102-148 | −47 | +193 | +153 (JS +116, q +0.13) | −15 |
| | seller blackholes us | 3 | +122 (16) | −$5…−21 (pays us) | −47 | +193 | −83 (homes −114, JS +31) | −17 |
| | trap (#5 not declined) | 6 | −116 (11) | $100-126 | 0 | 0 | 0 | 0 |
| LAN Lords AS10 (#1428 declined) | built | 6 | +210 (22) | $102-148 | −47 | +193 | +154 (JS +117) | −15 |
| | seller blackholes us | 3 | +123 (15) | −$5…−21 | −47 | +193 | −81 | −18 |
| | trap (#1428 not declined) | 6 | −132 (13) | $112-147 | 0 | 0 | 0 | 0 |

Routes (seed 1): Jumbo moves 15, 17-21, 24 to AS21 (from NC 27 or none); Claude 2 / LAN Lords move 9 or 10 and 11,
13-16, 18 to the seller (from NC or none). Claude 2 and LAN Lords give the same routes and gain: they substitute,
the sum of both is not +420. Most of every gain is paying Network Champions #1139 ($0.80 every Mb) less.

Blackhole world (coordinator request, placeholder set until the top-14 list arrives): `assumptions/w1-r9-bh.json`,
all 16 human-team ASes adjacent to us (2,3,4,6,7,8,10,11,12,21,22,23,24,26,27,28) run the drop-AS5 starter; AI seats
1, 9, 25 do not. 3 seeds, `target/cfsim-runs/w1r9-b50-bh*`. dU vs that world's baseline: Jumbo built +154 (18), peer
+13 (2); Claude 2 built +327 (25), none −188 (7); LAN Lords built +289 (22), none −120 (3). Inflated: NC (27) is in
the set, so the baseline pays #1139 for traffic NC drops; any route off NC "gains" that bill.

Limits: partners and everyone else run the starter (no failover, their real programs and deals unknown); Claude 2,
LAN Lords, Jumbo as providers are not in our switch's compiled price list (PR #55), so the sim ranks them by the
build default; sellers' own pre-settlement utility drops $480-550 (they carry our traffic to their Tier-1), which
the sim does not feed back into whether they would sign or keep carrying; absolute $ 5-10% off (R8 W1 −1.5%).

## Round 9 $0.50 buys — W3

Run 2026-12-09 21:10–21:16 CT [claude]. Sellers likely to sign before the cutoff: Claude 2 (AS9), Anycast Badgers
(AS10), spatulameow (AS19); Network Champions and Wi-Fighters dropped by the user. Terms as in the files in
`submission/buy-r9/` at 21:13: $0.50 per on-time Mb both ways above 140 free Mb, $0.50 back per Mb of ours that
is late or lost (net may go negative = seller pays us), cap $150 (C2, AB) / $300 (spat) either way, 1 round
(cfsim settle option `refund_late_mb` + `allow_negative`). Each buy ends the old peer files (C2 #166, #625; AB
#622; spat #632 and cache access #1480). Baseline = today's R9 = plain peering with all three (+ #1480).
Overlays `overlays/w3r9-b50-set-*.json`, seeds 1-3, storm failures; output `target/cfsim-runs/w3r9-b50-{normal,bh}-v2.txt`.
Blackhole world `assumptions/w3-r9-bh.json`: placeholder for the "top 14 blackhole us" set = every human
neighbour of ours (AS 3, 10, 11, 12, 14, 15, 16, 18, 19, 20, 30) runs `wasm/starter-drops-all-of-jal-as13.wasm`
(the W2 drops-all patch with AS29 -> AS13); AI seats (9, 17) deliver. Partner/GPT 1 columns are their sim
utility before settlements.

| World | Variant | dU mean (sd) | Settl. Δ | of which new file(s) | Tier-1 Δ | Value Δ (JS Δ) | GPT 1 Δ | C2 / AB / spat pre-settle Δ |
|---|---|---|---|---|---|---|---|---|
| normal | C2 + AB | +93.5 (4.0) | +51.8 | C2 +4.8, AB +0.8; #2021 +46 | −0.2 | +41.6 (+42.7) | 0 | −309 / −34 / −108 |
| normal | C2 + AB + spat | +72.6 (13.4) | −67.4 | spat −43, #1480 −82, #2021 +46 | −24.1 | +115.9 (+92.6) | −18 | −288 / −13 / −333 |
| normal | C2 alone | +92.7 (4.9) | +51.1 | C2 +4.8, #2021 +46 | −0.1 | +41.4 | 0 | −317 / +36 / −42 |
| normal | AB alone | +92.1 (5.2) | +50.9 | AB +4.8, #2021 +46 | 0 | +41.1 | 0 | +11 / −67 / −64 |
| normal | spat alone | −11.7 (12.3) | −111.9 | spat −47, #1480 −82, #2021 +11 | −24.0 | +76.2 (+52.6) | −18 | −32 / −42 / −349 |
| normal | none of the three | −251.0 (22.4) | −256.2 | #2021 −146, #1480 −82, #1805 −28 | −0.3 | +4.9 | −20 | −290 / −15 / −333 |
| blackhole | C2 + AB | +121.3 (4.2) | +23.0 | C2 +4.8, AB +18.2 (refund) | −0.2 | +98.1 (+45.7) | 0 | −234 / +7 / −46 |
| blackhole | C2 + AB + spat | +292.6 (15.0) | +116.1 | spat +90.6 (refund), AB +18.2, C2 +4.8 | −24.1 | +152.4 (+91.7) | −11 | −231 / +10 / −147 |
| blackhole | C2 alone | +102.9 (4.3) | +4.8 | C2 +4.8 | −0.1 | +98.0 (+45.7) | 0 | −234 / +24 / −29 |
| blackhole | AB alone | +49.2 (1.5) | +48.7 | AB +48.8 (refund) | 0 | +0.4 | 0 | 0 / −17 / −17 |
| blackhole | spat alone | +178.2 (17.5) | +100.6 | spat +98.1 (refund) | −24.0 | +53.6 (+44.7) | −11 | −40 / −10 / −157 |
| blackhole | none of the three | −86.8 (2.3) | −43.5 | #2021 −29, #1805 −14 | −0.3 | −43.6 | −14 | −282 / +14 / −147 |

Routes (seed 1): C2 or AB buys move 5-8 from 123455 (#2021) to the new provider (C2 wins when both); a spatulameow
buy moves 3 and 5 to AS19 and adds 24 via AS19 (unreachable today). "None" sends 9, 10, 19 via providers.

Read with care: the 140 free Mb swallow almost all C2/AB volume in the sim (bills ≈ $0-5), so their gain is the
#2021 saving plus Jane Street; spatulameow costs the $82 cache-access income (#1480) in the normal world, which
is why it is ≈ −$12 alone. In the blackhole world the spat/AB "gains" are mostly the per-Mb refund they pay us
(they drop everything we send them), plus inbound Jane Street traffic the drop does not touch; that depends on
the seller paying a negative settlement as the file says. The blackhole set is the placeholder, not the top-14
list. Earlier, superseded runs (flat $50 refund under 90%, no free Mb, cap $300) in `w3r9-b50-{spat,normal,bh}.txt`:
spat alone −59 / −82. Not modelled: other teams' unknown deals and programs (sim partners run the starter),
whether they sign, our buyers' routing; absolute $ 5-10% off (R8 W3 validation +4.3%).
