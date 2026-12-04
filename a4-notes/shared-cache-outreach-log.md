# Shared-cache outreach log

## Live signature check — November 18, 2026, 20:48:48 CT

Read-only API `as_of: 2026-11-19T02:48:48Z`:

| File | Placement | Signed partners besides JalebiStreet | Unsigned partners | Status |
|---|---|---|---|---|
| #999 | W2 east IXP0 | spatulameow, bevo_baddies | Burst Lanterns | Open; not an entered bid |
| #998 | W2 west IXP7 | bevo_baddies | Rapid Otters, Burst Lanterns | Open; not an entered bid |
| #995 | W4 east IXP4 | None | 123455 | Open; not an entered bid |
| #990 | W1 west IXP1 | 123455, Bmobile | None | Bidding; winning at 75 total |
| #991 | W3 east IXP4 | jknetwork, spatulameow | None | Bidding; winning at 75 total |
| #996 | W4 west IXP3 | Bmobile | None | Bidding; winning at 100 total |

Old W2 files #993 and #994 are **withdrawn**, resolving earlier screenshot
uncertainty. Existing external proposals #850 and #312 remain open, with
JalebiStreet and Lucky Comets unsigned; they are not our owner-led plans.

User requests backup files excluding unsigned partners: W2 east retains
JalebiStreet, spatulameow, bevo_baddies; W2 west retains JalebiStreet and
bevo_baddies. Excluding 123455 from W4 east leaves only JalebiStreet, which
cannot form a shared-cache bid: Round-3-update-agent-pickup.md section 4
requires two to four parties and sells shared caches only to joint bids.
No exclusion from W1 is implied by 123455 being unsigned in W4.
Every replacement still requires fresh signatures. A person must recheck
current status and minimum before upload/signing.

Built the two W2 fallback WASMs in `submission/shared_cache_signed_only_204848/`
with matching source, manifest hashes and website-text previews. Pricing used
the stated assumption of 50 credits each with at least 100 total: east 150,
west 100. Both compiled and passed embedded metadata/placement checks and
actual ABI2 settlement execution with zero payments and preserved state.
No new partner signatures, uploads or withdrawals were performed by the agent.

Human-sent messages and replies are separate from uploaded agreements,
signatures and bids. Evidence below is a user-supplied chat screenshot, not a
fresh API read. Times are Central; the November 18 date follows the conversation
context because the screenshot shows times but no date.

## Source sync update — November 18, 2026, `fbb674f`

Subsequent user request: build 50-credit-per-party variants using this latest
partner information. All eight are now packaged with matching source and
website-text previews in `submission/shared_cache_50_each/`. W1 west/east
totals: 150/100; W2: 200/200; W3: 100/150; W4: 100/100. The original source
crates remain unchanged. All eight compiled, embedded deal terms were checked,
and each WASM executed successfully with zero payments on initial and later-round
inputs. These are prepared escalation files, not evidence of signatures,
withdrawal completion, or permission from every partner to pay for both IXPs.

Synced Arnav's commits `c2caf21`, `4a931fd`, and `fbb674f`, preserving local
notes and edits. This supersedes the source comparison at `30d32d0` below:

- Both W2 files now include bevo_baddies: four parties, 25 credits each,
  100 total. The later screenshot entry below records their positive reply
  at 19:49; source inclusion alone does not establish a signature.
- Both W4 files now specify 50 credits per party, 100 total. The earlier
  50-total shortfall is fixed relative to the dated minimum, not verified
  against a new live auction read.
- All eight files omit the displayed "No payments ... in any round" clause.
  `cap: 0` and the zero-payment settlement remain unchanged. No fee is
  implemented or accepted by this change. Burst Lanterns' explicit no-ongoing-fee
  condition remains part of the chat evidence.
- W1/W3 memberships and bid totals are unchanged. No builds or website
  actions were performed as part of this sync.

## 123455 — November 18, 2026

### Sent by JalebiStreet at 16:08

> Hey, we’re putting together shared-cache joint bids in every world, with us owning and hosting. We’d split the auction cost equally: 25 credits each initially, and I’m willing to go up to 50 each if everyone agrees. A first cache saves an estimated $180 per round in Tier-1 fees, or $108 additional savings if you already have one cache. Across Rounds 4–9, that’s approximately $1,080 or $648 respectively. Interested? Which worlds would you join in, and are you comfortable with those credit limits? Can you be online tonight around 7:30–8:20 PM Central to sign updated bids if we’re outbid? Each raise needs everyone’s signature, and late bids can extend the auction past 8 PM.

### Replies shown under 123455 · 16:15

> W1, W4 would be perfect!

> I'll be online nw!

### Recorded status

- **Interested in W1 and W4.** These match our W1 west / IXP 1 and W4 east /
  IXP 4 outreach groups in the saved map.
- **User priority, November 18:** preserve 123455's place in both plans;
  user values including the leading team. Saved post-R3 standings show rank 1.
- **Positive availability reply** to the request to be online 19:30–20:20 CT.
  Preserve the exact wording above; no separately stated arrival or departure
  time and no guarantee of future presence.
- The sent offer communicates **25 credits each initially, ceiling 50 each**,
  subject to everyone agreeing. The reply does not separately confirm those
  amounts; record interest, not an executed credit commitment.
- **No hosting fee is mentioned in the sent message.** No fee agreement is
  evidenced by these replies. The private fee design remains unresolved.
- No agreement-file signature, auction bid or change to 123455's other cache
  commitments is established by this screenshot.
- Draft reconciliation: W4 east already reflects 25 each; the saved W1 west
  draft still has the earlier 20-each opening. Reconcile it with the communicated
  25-each offer before preparing an uploadable W1 file.

## jknetwork — November 18, 2026

### JalebiStreet messages shown at 16:16

> Hey aobut the cache

> lucky comets has not been responding to us, last round, they didn't even sign our peering agreement

> so i doubt they will sign in time

The previous-round peering statement is the user's report in this chat, not
independently checked here.

### jknetwork at 16:18

> are u down for a new agreement with the three of us?

### JalebiStreet at 16:18

> its probably worth making one without them, I can do that soon, I have texted a few people to try to figure out who is interested. BTW, I am planning on starting with 25 cr each, and going up to 50 right before the auction ends, is that acceptable to you?

### jknetwork at 16:18

> yea sure that works with me

### Recorded status

- **jknetwork explicitly accepts the proposed 25-credit initial contribution
  and up-to-50 contribution in chat.** This is not an agreement-file signature
  or an entered bid.
- **A new three-party agreement without Lucky Comets is being discussed.**
  Based on existing W3 / IXP 4 proposal #850, the likely lineup is JalebiStreet,
  jknetwork and Stray Otters. World, IXP and third team are inferred from that
  context, not stated in the screenshot. Confirm before building that lineup.
- For three parties at these terms: **75 credits initially, ceiling 150**.
  These are conditional totals, not a submitted bid.
- **Ownership is not stated in this exchange.** Our internal requirement is
  JalebiStreet ownership; the older #850 proposal names jknetwork as owner.
  jknetwork's assent to the amounts does not establish acceptance of a change
  in ownership.
- **No hosting fee is mentioned or agreed here.** No precise availability
  window is confirmed, though the replies establish activity at 16:18.
- Keep jknetwork on the outreach list at both eligible W3 IXPs. Their own
  owner-led proposal is a negotiation issue, not grounds to omit contact.
- The existing W3 draft groups are unchanged; the three-party group is recorded
  as a negotiated alternative pending confirmation of parties, ownership and fees.

## Direct-message sidebar inventory — November 18, 2026

User supplied a screenshot headed "DIRECT · NEWEST FIRST". All 15 teams on
the main outreach list, including jknetwork, have recent DM threads visible.
The sidebar timestamps record latest thread activity, not necessarily a reply
or the other team's login time. Message direction/content for the 13 teams
other than 123455 and jknetwork is not shown. World labels are transcribed
from the sidebar; they are not accepted bid memberships or chosen placements.

| Team | Sidebar worlds | Latest thread time (CT) |
|---|---|---|
| jknetwork | W3 | 16:18 |
| 123455 | W1 W2 W4 | 16:15 |
| spatulameow | W2 W3 | 16:11 |
| fastnetworkteam | W3 | 16:11 |
| Anycast Badgers | W1 W2 W3 | 16:11 |
| bevo_baddies | W2 | 16:11 |
| Burst Lanterns | W2 | 16:10 |
| networkarena | W1 W3 | 16:10 |
| Stray Lanterns | W1 | 16:10 |
| network | W1 W2 | 16:10 |
| Network Champions | W3 W4 | 16:09 |
| Stray Otters | W2 W3 W4 | 16:09 |
| Bmobile | W1 W4 | 16:09 |
| boneless | W1 W4 | 16:09 |
| Rapid Otters | W2 W4 | 16:09 |

No main-list team is missing from this sidebar. Only 123455 and jknetwork
have actual reply contents recorded above; the other teams' responses remain
unknown. Do not infer they are offline, nonresponsive or agreed from the
sidebar alone. Anycast Owls and dinnyrob19 remain fallbacks; Lucky Comets
remains excluded.

## Burst Lanterns — November 18, 2026

Screenshot explicitly shows "WED NOV 18". Times are Central.

### JalebiStreet at 16:10

Sent the same general outreach wording transcribed in the 123455 entry:
JalebiStreet owning/hosting, 25 credits each initially, up to 50 if everyone
agrees, first/second-cache savings and a request for 19:30–20:20 availability.
No hosting fee was disclosed in the sent message.

### Burst Lanterns at 16:32

> hi jalebi yeah im down for w2, 25 initially and up to 50 each if needed. we share ixp 7 and 0 so either should work for hosting. send over the file and source when ready, assuming no ongoing hosting fee

### Recorded status

- **W2 interested; explicitly accepts 25 credits initially and up to 50 each**
  in chat, conditional on **no ongoing hosting fee**.
- **Either IXP 7 or IXP 0 works** according to their reply, consistent with
  the saved map. This is location flexibility, not consent to joining both
  bids and paying twice.
- Requests the **agreement WASM and source** when ready; nothing sent by the
  agent, uploaded or signed as part of this record.
- Their reply does **not** confirm the requested 19:30–20:20 availability.
- The user's proposed hosting-fee design remains unresolved. Their conditional
  acceptance must not be treated as acceptance of a fee-bearing agreement.
  User must decide whether to offer no ongoing fee or negotiate different terms.
- W2 west is the existing draft that names Burst Lanterns; its older 20-each
  opening needs reconciliation with the communicated and conditionally accepted
  25-each opening before an uploadable file is built. W2 east is an eligible
  alternative, not a selected second commitment.

## Additional outreach — November 18, 2026

User explicitly reports "texted these 3" and supplies the DM sidebar screenshot.
Contact is therefore user-confirmed; times below are the sidebar's latest
thread times (CT). Message contents and replies are not shown.

| Team | Sidebar worlds | Latest thread time | Status |
|---|---|---|---|
| Silent Falcons | W1 W2 | 16:44 | Contacted; reply pending |
| Packet Lanterns | W2 | 16:44 | Contacted; reply pending |
| LAN Lords | W1 | 16:42 | Contacted; reply pending |

This expands the tracked outreach list from 15 to 18 teams. No financial
acceptance, hosting-fee agreement, availability confirmation or signature is
established by this screenshot. Existing proposed bid groups are unchanged.

### Further contacts reported by user

User additionally reports texting **dinnyrob19** and **Net_doesnt_work**.
Date: November 18, 2026; exact message times and contents not supplied.
Both are **contacted, reply pending**. Their relevant placements in the saved
map are W4 east for dinnyrob19 and either W3 IXP for Net_doesnt_work.
dinnyrob19 remains a deprioritized fallback; contacting them does not undo
that preference. Outreach now tracks **20 teams**. No new terms or signatures
are confirmed by this update.

## Latest screenshots compared with Arnav's source — November 18, 2026

Fetched and fast-forwarded `p4-main` from `9bebc25` to `30d32d0`, preserving
local edits. Reviewed all eight `examples/agreements/shared_cache/*/src/lib.rs`
files. This comparison verifies source, not website uploads, signatures, or
reproducible WASM builds. All times below are Central, from user screenshots.

| Partner | Actual reply | Included in Arnav's source | Remaining issue |
|---|---|---|---|
| Bmobile | 18:54: W1 and W4, up to 50 each; online 19:45–20:30. 19:26 asks for the agreement | W1 IXP1 and IXP2; W4 IXP3 | Availability ends before the reported 21:00 close; no explicit consent to paying for two wins in W1 |
| spatulameow | 19:21: "yeah down!", "for all worlds potentially"; user promises inclusion at 19:24 | W2 IXP0 and W3 IXP4 | These are their eligible placements in the saved map; exact ceiling and closing-time availability not separately confirmed |
| LAN Lords | 19:01: only interested if allowed to own, citing prior joint-bid experience | Omitted | Conflicts with JalebiStreet's ownership requirement; no acceptance of our owner-led offer |
| Rapid Otters | 18:14: "Sounds good, we can do IXP 7 in world 2" | W2 IXP7 only | Matches reply; W4 participation is not confirmed, despite older local draft |
| Burst Lanterns | 16:32: W2, 25 initially / 50 maximum, either IXP7 or IXP0, assuming no ongoing fee; wants file and source | W2 IXP7 and IXP0 | Source has zero payments, matching their condition; either placement does not explicitly authorize paying for both |
| jknetwork | 16:18: accepts 25 initially / 50 later and proposes a new three-party group | W3 IXP3 with us; IXP4 with us and spatulameow | Confirm final group and JalebiStreet ownership; the earlier owner-led offer was jknetwork's, and the screenshot does not name the third party |
| 123455 | 16:15: "W1, W4 would be perfect!", "I'll be online nw!" | W1 IXP1 and W4 IXP4 | Positive response to the 25/50 proposal; no fresh availability confirmation for the reported 21:00 close |

All six interested partners are represented. LAN Lords is the only one of the
seven screenshot partners omitted, for an explicit ownership conflict. Lucky
Comets remains excluded. None of these chats establishes a signature.

### Source terms and unresolved differences

- All eight files: JalebiStreet first/owner, 25 credits per party, no links,
  `cap: 0`, and a settlement returning no payments. Their readable terms
  explicitly promise **no payments after the auction in any round**. This
  implements no service fee, not the earlier unresolved 80%-of-savings idea.
  Burst explicitly requires no fee; the sent general outreach disclosed none.
- W1: west IXP1 = 75 total; east IXP2 = 50. W2: both placements = 75.
  W3: west IXP3 = 50; east IXP4 = 75. W4: both placements = 50.
- Arnav's Round 4 notes record W4 minimum 55, `as_of`
  **2026-11-18T22:47:06Z (16:47:06 CT)**. Both 50-credit files fall below
  that dated minimum. At that minimum, equal integer shares of 28 each
  would total 56; 30 each would total 60. These are options, not changes made
  or currently verified winning amounts. A person checks the live minimum.
- No 50-per-party escalation variants are present in these eight sources.
  Increasing a bid needs a changed file and all signatures again.
- The user permits preparing both IXPs and overlapping partners. Arnav's
  note saying "one file per world" / "Pick one file" is not a user decision
  to abandon that plan. Counterpart consent and enough credits for both
  possible wins remain distinct requirements.
- The user says in screenshots that Ed moved the auction to **21:00 today**
  (18:25 to Rapid Otters, 19:28 to Bmobile). This comparison has not verified
  Ed or a live schedule; the outreach's 19:30–20:20 window is outdated if so.
- Older JSON drafts and strategy groups are historical proposals, not the
  current Rust file contents; many still contain 20-credit openings or
  unconfirmed partners. Do not use those JSON amounts as upload instructions.

Validation: all eight source bid totals equal their per-party shares; each
listed partner is eligible at the specified IXP in the saved draft candidate
map (`as_of` 2026-11-18T21:11:17Z). No source changes, builds, uploads, or
messages were performed during this comparison.

### Spatulameow follow-up — November 18, 19:44 CT

New user-supplied screenshot adds:

> i think we neighbors in 2 3 so shared cache would be really good there i think

This specifically supports W2 and W3 participation following their earlier
"all worlds potentially" reply. Both existing source files already include
them: W2 east IXP0 with JalebiStreet and Burst Lanterns, and W3 east IXP4
with JalebiStreet and jknetwork. Each currently specifies 25 credits per
party, 75 total, JalebiStreet ownership and zero ongoing payments.
No source change is needed for this update. The reply does not separately
confirm the 50-credit ceiling, availability at the reported 21:00 close,
or a signature.

## Agreement replacement and replies — November 18, 2026

Evidence: three new user-supplied chat screenshots. Times are Central.

| Team | New evidence | Recorded status |
|---|---|---|
| bevo_baddies | 19:49: "Hi! That sounds good if you're still planning to make the deal" in reply to our owner-hosted, 25-initial/up-to-50 offer. User at 19:50 says "yup, we can!", then "updating the agreement" and "sent!" | Positive W2 response; user reports sending the updated agreement. File ID, exact IXP, signatures, and consent to two simultaneous bids are not shown |
| spatulameow | User at 19:54 asks them to agree to withdraw because another participant was added, promises an immediate resend, then says "actually, just sent over the new agreement". At 19:57 they reply "ok!" | Replacement acknowledged in chat. Neither completion of the old withdrawal nor signing the replacement is established |
| Bmobile | At 19:30 replies "oo ok" after user says the auction was delayed to 21:00 on Ed | Acknowledges the reported later close; does not explicitly extend previously stated 19:45–20:30 availability |

The new bevo_baddies response supports their inclusion in the W2 source.
The replacement exchange is consistent with adding them to the W2 east group,
but the screenshot does not name the agreement world, IXP, or file ID. Keep
that association inferred until checked in agreement state. Check both old
and new agreement status before treating withdrawal or replacement as complete.
No agent website actions were taken. The Bmobile "Ok, we are implementing
this as well" message above the November 18 separator belongs to an older
conversation and is not cache-signature evidence.

### Bmobile placement confirmation — November 18, 20:33 CT

New screenshot: Bmobile asks at 20:16 whether the W4 cache will be installed
at IXP3; user replies "ya" at 20:33. This confirms the communicated placement
matches `w4_west_ixp3`: JalebiStreet and Bmobile, 50 credits each, 100 total.
It does not establish installation, signing, or a live bid. The text about
bidding higher because no one else responded is still in the composer and
is not a sent message. Bmobile is the only confirmed W4 IXP3 partner in the
reply evidence recorded here; this is not a fresh check of all chats.
