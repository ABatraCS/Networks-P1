# Round decision log

One section per round, newest first. Each row is one decision: what we chose,
why, where it lives (agreement file #, commit, file), and what must be undone
or revisited later. Status words: **done** (a person confirmed it on the
website), **to do** (a person still has to click), **proposed** (not yet agreed
by the team), **reverted**. API numbers carry their `as_of`; a person checks
the website before clicking.

Agents: add a row whenever a decision is made or its status changes, and move
every open "Revisit" item into the next round's section when that round starts.

## Round 4 (cutoff 2026-11-20T04:00Z)

Auction 2 lot state as of 2026-11-18T22:47:06Z. Auction close moved to
9 PM CT on 2026-11-18 (per the team's chat with Rapid Otters; check the site).

### Auction 2

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| All | Joint bids on the shared cache, 25 cr per party, JalebiStreet owns and installs; no links; `settle` pays nothing (`cap: 0`), and the reads no longer promise "no payments" | Partners agreed in chat; a shared cache serves only parties at its install IXP, so one file per IXP was built. The promise was dropped to keep a later, separately signed service fee open | `examples/agreements/shared_cache/`, one crate per world and IXP | Built. **To do**: upload one file per world; every party signs before close | Install at the IXP the signed file names; it cannot be moved |
| W1 | West IXP 1: 123455 + Bmobile (75 cr); east IXP 2: Bmobile (50 cr) | Min 50; west serves both partners | `w1_west_ixp1`, `w1_east_ixp2` | Built | — |
| W2 | West IXP 7: Rapid Otters + Burst Lanterns + bevo_baddies (100 cr); east IXP 0: Burst Lanterns + spatulameow + bevo_baddies (100 cr) | Min 55; both files clear it. Rapid Otters is served only at the west IXP, spatulameow (sector 0) only at the east; Burst Lanterns and bevo_baddies (sector 7) at both. Four parties is the maximum | `w2_west_ixp7`, `w2_east_ixp0` | Built | Pick one file; west recommended |
| W3 | West IXP 3: jknetwork (50 cr); east IXP 4: jknetwork + spatulameow (75 cr) | Min 50; spatulameow (sector 4) is served only at the east IXP | `w3_west_ixp3`, `w3_east_ixp4` | Built | East serves both partners |
| W4 | West IXP 3: Bmobile; east IXP 4: 123455; 50 cr per party, 100 cr total | Min 55; raised from 25 each (50 total), which would have been refused. No single IXP serves both partners. We had 185 cr free at 22:47Z | `w4_west_ixp3`, `w4_east_ixp4` | Built | Pick one file; the partner must have 50 cr free |

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | Counteroffer to Network Champions (AS 27) transit #1139 ($0.80/Mb on time, $600 cap, 3 rounds): **$0.70/Mb on time, $300 cap, 1 round**. A reads line (text only) says we incorporate the link into our switch if they sign by 9:50 PM CT Nov 19 | Their source checked; pays only for on-time Mb, so it costs less than the $1/Mb our homes pay. Estimated gain +$100–135 a round at $0.70, not their $250, since we already drop outbound Web/Video at the Tier-1. 1 round lets us measure before committing. Cap cut from $600 to $300: R3 W1 traffic with sectors 5–7 is ~250–350 Mb a round, $150–245 at $0.70 on time | `examples/agreements/nch_transit/w1_jal_buys_from_nch` (`.rs` and `.wasm` in `nch_transit/`; wasm sha256 `2ed9413d…`) | Built. **To do**: upload and offer; decline #1139 if they sign ours | After the round: compare payments to NCH with the Tier-1 fee saved; decline renewal if it lost money |

### Carried forward from Round 3

Status of the Round 3 "to do" rows is not confirmed; check the website.

- W1: re-offer backup (#710, #880) if unsigned; restore or confirm the
  #880 crate revert.
- W2: re-offer backup (#881, #716) if unsigned; decide whether #434 renews;
  remove W2-EXPORT-002 if #498 ends after Round 4.
- W3: #849, #713 renew unless declined; re-offer Lucky Comets peering
  (#809) once the W4 rules are gone.
- W4: delete W4-EXPORT-001/002 before this cutoff unless #876 renews;
  decide whether #509 renews.
- W2, W4: confirm #806, #811 were withdrawn; price local traffic inside the
  transit file instead.
- All: re-offer unsigned peering (#804–#812); check who #634 is with (W1).
- Switch: rerun the cross-world rule audit, the peer+transit end-to-end run
  and the practice regression; settle the diary format numbering before
  merging PR #49 or #51; attach `switch-v15.wasm` to release `v3.0.0`.

## Round 3 (cutoff 2026-11-18T04:00Z)

Agreement status as of 2026-11-18T03:30:18Z.

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | Buy backup from both opposite-pass partners: network and Stray Lanterns, $0.50/$0.50/$10/$3, 1 round, cap $200 | Only a file signed before the cutoff covers Round 3; no standby fee, so a second offer costs nothing unless used | #710, #880; `examples/agreements/backup_oneway/` | Uploaded; both unsigned at 03:30Z | If neither signed, re-offer for Round 4 |
| W1 | Source for #880 reverted in the crate (`w1_jal_buys_from_stray_lanterns/src/lib.rs`, saved 21:28 back to $0.80, 3 rounds) | The uploaded wasm and the flat `.rs`/`.wasm` copies have the Round 3 terms ($0.50, 1 round); a rebuild from the crate would not | `examples/agreements/backup_oneway/` | Open | Restore the Round 3 terms in the crate, or confirm the revert was intended |
| W1 | Sell backup to Stray Lanterns, cap $100, no Trading refund | Backup income from our crossing | #711 | Unsigned at 03:30Z | — |
| W2 | Buy backup from bevo_baddies (same terms), beside the two-way file with Burst Lanterns | Same as W1 | #881, #716 | Both unsigned at 03:30Z | Re-offer for Round 4 if unsigned |
| W3 | Two-way backup with Stray Otters; sell backup to jknetwork | Opposite-pass cover | #849, #713 | Signed, Round 3 | Renews unless declined |
| W4 | Sell backup to boneless; buy from boneless or Anycast Owls | Opposite-pass cover | #714 signed; #882, #715 unsigned | Partly signed | — |
| W4 | Rapid Otters buys transit from us, $0.50/Mb, cap $300, beside peering #636 | Valued at about +$100–160 a round (`harness/W4/notes.md`) | #876 | Signed, Round 3 | Renews unless declined; this ties to the W4 switch rules below |
| W2 | Buy transit from 123455 (cross-ring) and RedBull | Reach beyond our sector | #434 (Round 3), #498 (Rounds 3–4) | Signed | Decide whether #434 renews |
| W4 | 123455 buys transit from us | Transit income | #509 | Signed, Round 3 | Decide whether it renews |
| All | Offer peering to every missing neighbour on the Urgent tab | Free reach to their customers | #804–#812 | #804, #813 signed; the rest unsigned | Re-offer unsigned ones |
| W2, W4 | Withdraw peering with 123455 where we already have transit with them | A peer label on a transit pair can strip the routes the transit pays for; metering can't split local from pass-through traffic, so peering saves nothing | #806, #811 | **To do**: withdraw before the cutoff | Price local traffic inside one transit file instead |
| W3 | Withdraw peering with Lucky Comets for Round 3 | The W4 Rapid Otters export rules also fire in W3, where AS18 is Lucky Comets: we would leak seven peers' routes and carry that traffic unpaid | #809 | **To do**: withdraw before the cutoff | Re-offer once the W4 rules are gone |
| W1 | Check who old-form peering #634 is with | The W1 LAN Lords route swap (W1-EXPORT-001/002) does nothing without an agreement with LAN Lords | #634 | To do | — |

### Switch

| Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|
| Build the Round 3 switch from merged `p4-main` (f6d507b: W4 Rapid Otters exports + W2 RedBull local-only) | One program runs in all four worlds, so it needs both rules; the earlier `5dae3553…` build has the W4 rules but not W2-EXPORT-002 | `~/Downloads/switch-v15.wasm` = `switch-v14.wasm` = `submission/switch.wasm`, sha256 `32a90cad…0303d5`, 285,032 B. `make test` 135/135; `make test-realistic` all suites pass except `a4_diary_volume::sampled_delivery_and_volume_agree_with_the_simulators_meter`, which already fails on base 48d77a9 | **Uploaded** by a person just before the 04:00Z cutoff (told to the agent at about 22:00 CT; the read API does not show the submitted program, so this is not independently checked). Which of v14/v15 was sent and the dry-run result are not recorded; the two files are identical | Three wider checks were started and stopped unfinished at 21:56 CT: cross-world rule audit, end-to-end run with a peer and a transit file on one pair, practice regression against 96a2291. Rerun before Round 4 |
| Keep `switch-v13.wasm` as the fallback without the W4 rules | Built from f6f7350, before the merge: W2 RedBull rule only, no Rapid Otters exports. Use it only if the W4 exports must not ship | `~/Downloads/switch-v13.wasm`, sha256 `1cc2075a…ab0b5d`; the pre-merge tree passed 132 unit tests, the binary itself was not tested | Not uploaded | — |
| W4-EXPORT-001/002: announce our sector 2–3 peer routes to AS18, and the reverse | Rapid Otters is paying for transit and may be labelled a peer because of #636 | `examples/a4_switch/src/policy_rules.rs`, b542e383, de388a8e (PR #50, merged 2026-11-18T02:52Z) | In the rebuilt switch | **Before the Round 4 cutoff:** delete both rules unless #876 renews |
| W2-EXPORT-002: treat RedBull (AS14) as local-only when we are AS29 | We pay RedBull $0.85/Mb for the W2 microwave cross-ring link (#498), so its routes serve only our own homes and companies; no neighbour's traffic may reach RedBull through us, as for 123455 in W2-EXPORT-001 | `examples/a4_switch/src/policy_rules.rs`, f6f7350; unit tests in `tests.rs`, simulator test in `tests/a4_policy_exports.rs` | In v14/v15 | Remove if #498 ends (Rounds 3–4). Seat AS29 is ours only in W2, so it fires nowhere else |
| Hold PR #49 (peer heartbeats) and PR #51 (route log reservation) out of Round 3 | #49: no measured gain, recovery could hold a working link down, loosens a failing test; #51: no live log has lost a route yet. Both claim diary format 7 and record kind 22 with different meanings | Reviews on PRs #49 and #51; follow-up work on local branch `peer-heartbeat-calls-only` (not pushed) | Not merged | Decide the format numbering before merging either |
| Tag the Round 3 commit `v3.0.0` (7d564db) and publish release "Round 3" (replaces the earlier `round-3` tag) | Round 2 ran tag 2.0.0 (`eb3111d7…` when built from the tag). The tagged commit's switch source is the same as f6d507b, the uploaded build | git tag `v3.0.0`; GitHub release "Round 3" (no wasm attached: the uploaded file isn't in the repo) | Done | Tag each round's switch the same way; attach `switch-v15.wasm` with `gh release upload v3.0.0` |
| Round 3 switch over the Round 2 switch (2.0.0) | Three behaviour changes since 2.0.0. The exit tie-break (1b531316) took backup delivery from 2–51% on time to 100%; kit sim: $0 healthy, +$22–241 in storms with backup, −$4 to −$9 only for peered landslide with no backup ([backup-transit.md §4](backup-transit.md)). The W4 exports and W2 RedBull local-only rule are routing only, tested by unit and policy tests | 2.0.0..v3.0.0 | Decided | A side-by-side kit run of 2.0.0 vs now (storm, loads 1× and 2×) was stopped part-way; rerun before Round 4 if wanted |

### Principles decided this round

- Don't add a peering file on top of transit with the same team: one label
  routes the traffic and every file bills the same bytes. Put any discount
  for local traffic inside the transit file (free allowance, paid-peering
  shape, or a lower price).
- Sell transit only to neighbouring sectors, never to sector-mates; a
  cross-ring link is the real transit-hub play (Auction 2).
