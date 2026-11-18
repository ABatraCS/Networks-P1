# Round decision log

One section per round, newest first. Each row is one decision: what we chose,
why, where it lives (agreement file #, commit, file), and what must be undone
or revisited later. Status words: **done** (a person confirmed it on the
website), **to do** (a person still has to click), **proposed** (not yet agreed
by the team), **reverted**. API numbers carry their `as_of`; a person checks
the website before clicking.

Agents: add a row whenever a decision is made or its status changes, and move
every open "Revisit" item into the next round's section when that round starts.

## Round 3 (cutoff 2026-11-18T04:00Z)

Agreement status as of 2026-11-18T03:30:18Z.

### Agreements

| World | Decision | Why | Where | Status | Revisit |
|---|---|---|---|---|---|
| W1 | Buy backup from both opposite-pass partners: network and Stray Lanterns, $0.50/$0.50/$10/$3, 1 round, cap $200 | Only a file signed before the cutoff covers Round 3; no standby fee, so a second offer costs nothing unless used | #710, #880; `examples/agreements/backup_oneway/` | Uploaded; both unsigned at 03:30Z | If neither signed, re-offer for Round 4 |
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
| Rebuild `submission/switch.wasm` with the W4 Rapid Otters exports | The 18:19 build predates b542e383, so it lacks the rules | sha256 `5dae3553…`; `make test` 135/135 | **To do**: upload and pass the dry run | — |
| W4-EXPORT-001/002: announce our sector 2–3 peer routes to AS18, and the reverse | Rapid Otters is paying for transit and may be labelled a peer because of #636 | `examples/a4_switch/src/policy_rules.rs`, b542e383, de388a8e | In the rebuilt switch | **Before the Round 4 cutoff:** delete both rules unless #876 renews |

### Principles decided this round

- Don't add a peering file on top of transit with the same team: one label
  routes the traffic and every file bills the same bytes. Put any discount
  for local traffic inside the transit file (free allowance, paid-peering
  shape, or a lower price).
- Sell transit only to neighbouring sectors, never to sector-mates; a
  cross-ring link is the real transit-hub play (Auction 2).
