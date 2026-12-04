# Owner-hosted shared caches: Auction 2

## Decisions and status

- User, 2026-11-18: JalebiStreet owns and hosts every shared cache we propose.
- User, 2026-11-18: prepare proposals at both of our IXPs wherever possible,
  to have more potential partner groups for the auction.
- User, 2026-11-18: the same partner may participate in two bids at different
  IXPs. Overlap is allowed; each partner must agree to the separate commitments.
- User, 2026-11-18: exclude Lucky Comets from shared-cache outreach because
  they have not replied to the user's message. This is a reported non-response,
  not proof that they have been offline. Reconsider only if the user revises
  the exclusion.
- User, 2026-11-18: deprioritize dinnyrob19 because they were not ready until
  the very last minute last time. Keep them as a fallback, not excluded.
- User, 2026-11-18: Rapid Otters is online now (user-reported observation;
  exact observation time not supplied). The user expressed concern about
  working with Anycast Owls; treat them as lower-priority, not excluded.
  dinnyrob19 remains a fallback because of last-minute readiness last time.
- User, 2026-11-18: include both Rapid Otters and 123455 in W4 east despite
  their existing cache-bid participation. Selected outreach group: JalebiStreet
  (owner), Rapid Otters, 123455 and boneless at IXP 4. Subsequently revised
  to initial 25 credits each (100 total), maximum 50 each (200 total).
  123455 has since expressed interest (see outreach log); full counterparty
  acceptance and the recurring fee rule remain unconfirmed.
- User, 2026-11-18: prioritize including 123455 in W1 and W4 because they
  are leading and have replied positively. Saved post-R3 standings list them
  at season rank 1 (`auction-2-standings-r3.json`); this is dated performance
  evidence, not a guarantee of responsiveness. Preserve their place in our
  W1 west and W4 east plans while confirming the actual agreement terms.
- User, 2026-11-18: explain partners' Tier-1 savings in the outreach message.
- Screenshot, November 18 at 16:18 CT: jknetwork proposes a new three-party
  agreement without Lucky Comets and explicitly accepts 25 credits each
  initially / up to 50 each in chat. Likely W3 IXP 4 with JalebiStreet,
  jknetwork and Stray Otters, inferred from #850; exact lineup and location
  need confirmation. Conditional three-party totals: 75 / 150 credits.
  Ownership and hosting fee are not addressed. Keep jknetwork in outreach
  at both W3 IXPs; the older owner-led proposal does not exclude them.
  See [outreach log](shared-cache-outreach-log.md) for the transcript.
- User, 2026-11-18: split upfront auction credits equally among all parties,
  including JalebiStreet. This does not decide or remove the recurring fee.
- User, 2026-11-18: propose 20 credits per party initially, with willingness
  to raise to a ceiling of 50 credits per party, including competing in W3
  and W4 despite existing proposals. Four parties: 80 initial / 200 maximum
  total; three parties: 60 initial / 150 maximum. Partners have not agreed
  to these amounts. W4 east subsequently changes to 25 each initially as
  recorded above; other draft openings remain 20 each. Check the actual
  minimum before submitting any file.
- User requested proposing a service fee using 80% of secondary-cache
  savings. That basis gives $86.40 per 10-second round (0.8 × $108).
  Clarification pending: flat $86.40 for all partners, or $144 for a first
  cache and $86.40 for a second. No payment rule has been finalized.
- User, 2026-11-18: ask whether partners will keep bidding near the close and
  be online November 18, 7:30–8:20 PM Central, to sign updated files. Agree
  bid ceilings beforehand; availability and willingness are not yet confirmed.
- Still undecided: final partners and their acceptance of the proposed amounts,
  recurring service charges, and participants' acceptance of combined costs
  when joining both IXP bids.
- Screenshot, November 18 at 16:32 CT: Burst Lanterns accepts W2, either IXP
  7 or 0, at 25 credits each initially / up to 50, **assuming no ongoing
  hosting fee**. Requests file and source. Record conditional chat acceptance;
  do not implement a recurring charge as though accepted. No closing-window
  availability or participation in both bids is confirmed. The user has not
  yet decided whether to accept their no-fee condition.
- Human outreach has started: the user supplied a screenshot of a message to
  123455 at 16:08 and replies at 16:15 (November 18 CT, date from conversation
  context). They expressed interest in W1/W4 and said "I'll be online nw!".
  See [outreach log](shared-cache-outreach-log.md) for the exact sent terms,
  reply and evidence limits. No upload, signature or bid for our new proposals
  is evidenced by this screenshot. The agent has sent no messages or game actions.
- Subsequent user screenshot: all 15 main outreach teams, including jknetwork,
  appear in the DM sidebar with latest thread times 16:09–16:18 CT. The
  [outreach log](shared-cache-outreach-log.md) records every row. Actual reply
  contents at that point were available only for 123455 and jknetwork;
  the later Burst Lanterns reply is recorded above. Sidebar activity does
  not confirm acceptance or online status for the other teams.
- User reports contacting three additional teams: Silent Falcons (W1/W2,
  sidebar 16:44 CT), Packet Lanterns (W2, 16:44), and LAN Lords (W1, 16:42).
  This brought outreach to 18 teams. Replies and terms are pending; proposed
  bid groups are unchanged. See [outreach log](shared-cache-outreach-log.md).
- User additionally reports contacting dinnyrob19 (W4 east) and
  Net_doesnt_work (both W3 IXPs). Exact times not supplied; replies pending.
  Outreach now tracks 20 teams. dinnyrob19 remains a lower-priority fallback.

## Partner savings: published-demand estimate

For an AS receiving its first cache, in a 10-second round:

| Quantity | Calculation | Result |
|---|---|---|
| External Web + Video demand | 9 + 21 Mb/s | 30 Mb/s |
| Diverted from Tier-1 by first cache | 30 × 40% | 12 Mb/s |
| External volume diverted | 12 × 10 s | 120 Mb |
| Gross Tier-1 fee saving | 120 × $1.50/Mb | **about $180 per round** |
| Six-round gross saving, R4–R9 | $180 × 6 | **about $1,080** |

These are game dollars, not credits. This is 40% of the external-content
component, not 40% of the entire Tier-1 bill. It uses average published demand,
not a partner's private statement. Actual packet counts, traffic reaching the
Tier-1 meter, cache availability and delivery affect realized results. The
six-round estimate assumes installation for R4 and service through R9.

Any recurring dollar charge reduces the partner's net saving. For a flat fee
F per round, fee saving after that charge is approximately $180 − F; this
does not include changes in home income or other settlement charges. No fee
has been chosen. A second cache serves 40% of the remaining 60%, so its
incremental gross saving at these rates is about $108 per round, not $180.

Sources: `rules.json` (`traffic.external`, `hardware.shared_cache.share`,
`tier1_fee_per_mb`); `worlds/practice/full.toml` (`duration_ms = 10000`);
`a4-notes/auction-2-dollar-analysis.md`; Auction 2 items and Round 3 update.

## Both-IXP preparation

The eight draft specifications are in `shared-cache-bid-drafts/`. They retain
geographically eligible partner seats per placement, with visible cache
commitments, AI flags and saved R3 ranks. Excluded seats are preserved under
`excluded_candidates` for provenance. They are candidate pools,
not selected four-party deals. Select one to three partners per file.

### Proposed outreach groups, not confirmed parties

Prepared November 18 from the 3:11 PM CT snapshot below; a later refresh did
not complete. The initial groups prioritized human teams with visible
bid/signature activity and no visible same-world winning cache-service bid.
The user subsequently allowed overlap across different IXPs, excluded Lucky
Comets and deprioritized dinnyrob19. Rank alone does not prove availability,
and a missing winning bid does not prove no commitment.

| World / placement | Proposed partners, in addition to JalebiStreet | Equal contribution |
|---|---|---|
| W1 west / IXP 1 | 123455, Bmobile, boneless | 1/4 each |
| W1 east / IXP 2 | network, Stray Lanterns, networkarena | 1/4 each |
| W2 west / IXP 7 | Rapid Otters, Burst Lanterns, network | 1/4 each |
| W2 east / IXP 0 | bevo_baddies, spatulameow, Stray Otters | 1/4 each |
| W3 west / IXP 3 | Anycast Badgers, fastnetworkteam | 1/3 each |
| W3 east / IXP 4 | spatulameow, Stray Otters, networkarena | 1/4 each |
| W4 west / IXP 3 | Bmobile, Stray Otters, Network Champions | 1/4 each |
| W4 east / IXP 4 | Rapid Otters, 123455, boneless (user-selected outreach group) | 1/4 each |

Following the user's availability/preferences update, the assistant proposes
Rapid Otters in W4 east and Network Champions in W4 west as replacements for
Anycast Owls. The user subsequently selected Rapid Otters + 123455 + boneless
for east; west remains an assistant proposal. Counterparty acceptance is
unconfirmed for both groups. Anycast Owls is a lower-priority fallback at either IXP; dinnyrob19
is a fallback at the east IXP. Rapid Otters is not eligible at our west IXP.

The user-pasted ledger through November 18, 15:49 CT shows Network Champions
placing bids at 08:00 and their W4 private-cache bid being outbid at 15:41.
That updates the older cache-bid snapshot; it does not show they were online
at 15:41. Rapid Otters and 123455 were already in jknetwork's W4 shared-cache bid in the
15:11 API snapshot, also recorded at 13:04 in the pasted ledger. Confirm
their acceptance of our additional offer; the user has chosen to include
both despite that commitment. If the other cache also serves their homes,
use the marginal second-cache savings when describing our offer.

Source ledger: user attachment
`/home/karmanyaahm/.codex/attachments/ed42f94e-d29f-4c29-9e2d-bc430a3a0dcb/Pasted text.txt`.
Overlap across different IXPs remains allowed. An overlapping partner owes
both agreed shares if both bids win, and the second cache has diminishing
benefit. No outreach has been sent by this work.

W3 west is the thinner candidate pool; jknetwork is another eligible candidate,
but is proposing its own owner-hosted cache. Stray Otters has already signed
that W3 proposal (#850), and boneless has signed GPT 1's W4 proposal (#312).
Neither proposal was fully signed in the snapshot. Ask about those commitments
before counting either team in our groups; do not imply they have switched.
W1 LAN Lords is an east-side alternative, with no visible activity signal in
the dashboard. Lucky Comets remains geographically eligible at the relevant
IXPs but is excluded from outreach by the user's non-response decision.
dinnyrob19 remains geographically eligible in W4 east but is a lower-priority
fallback based on the user's prior experience, not a claim about current login.

Use totals divisible by the final party count for exactly equal whole-credit
shares. Initial amount is 20 per party, except W4 east at 25, and the ceiling
is 50 per party, subject to every partner's agreement. Two bids in a world
independently commit JalebiStreet: 40 credits combined initially (45 in W4),
up to 100 combined at both ceilings
if both win. Obtain each participating team's agreement to its combined costs.

| World | JalebiStreet AS | West IXP | East IXP |
|---|---|---|---|
| W1 | 5 | 1 | 2 |
| W2 | 29 | 7 | 0 |
| W3 | 13 | 3 | 4 |
| W4 | 13 | 3 | 4 |

Map, bids and proposals: read API `as_of = 2026-11-18T21:11:17Z`
(November 18, 3:11 PM CT). Recheck before acting. Ranks are the user-supplied
post-R3 standings, not measures of willingness or availability.

Both placements bid on the **same shared-cache lot within a world**. Preparing
two groups broadens recruitment; it does not establish a higher probability
of winning. If both files are fully signed and accepted, both bids can win.
Each holds its own contributions, and accepted bids cannot be withdrawn.
There is no either/or protection in the supplied joint-bid template. Before
entering both, decide whether we and any overlapping partners are willing and
able to fund both. Overlapping beneficiaries receive diminishing cache gains.

Sector-mates are eligible at both IXPs; adjacent-sector teams generally only
at the corresponding side. A bid can have at most four parties including us.
The first party owns the item; the owner installs it, and a jointly won item
cannot subsequently move or be sold. Separate connectivity must support
cache delivery; the joint-bid file's `links` remain empty.

## Existing offers and competing proposals

At the snapshot above, W3 #850 names jknetwork as owner, with JalebiStreet,
Stray Otters and Lucky Comets at IXP 4. It proposes 13 cr each, 52 total.
W4 #312 names GPT 1 as owner, with JalebiStreet, Lucky Comets and boneless at
IXP 4. It proposes 15 cr each, 60 total. Both state no dollar payments, have
cap zero, and await our and Lucky Comets' signatures. These are summaries of
API metadata, not verified source/WASM behavior.

Neither satisfies our ownership requirement. A competing owner-led file must
be independently agreed and signed. A higher proposed total does not replace
the original file, transfer signatures, or establish the current auction
minimum. No existing offer has been withdrawn or declined by this work.

## Credit contributions and hosting charges

Ownership does not require a larger credit share. Covering a larger share can
be offered as part of the bargain, but it does not create a right to impose
new charges later. Decide the credit split and all recurring payments together,
and disclose them in both the plain-language clauses and settlement program.
A winning joint-bid agreement runs through season end and cannot be declined.

The partner comparison must show gross Tier-1 savings, recurring charges and
remaining net benefit separately. Existing border meters aggregate traffic;
do not call all Web/Video bytes cached content or charge them as such without
a justified accounting rule. Check for double billing with existing agreements.

## Completion checklist

1. Select partners for each placement and obtain their interest manually.
2. Agree each total, contribution, maximum bid and recurring-payment rule.
3. Decide concurrent-bid exposure, including shared partners and our budget.
4. Build each agreement with JalebiStreet first; verify embedded parties,
   world, shares, lot, clauses and payment behavior locally.
5. A person checks the current lot minimum, uploads WASM plus source and
   coordinates signatures. An outbid raise requires a new signed file.
6. A person installs each won cache at its agreed IXP before the cutoff.

Outreach text: [shared-cache-outreach-message.md](shared-cache-outreach-message.md).
