# Ethically dubious practices

Hardball tactics we have considered, which rule each one falls under, and what
was decided. Keep every entry, including the ones we reject; the final report
can draw on both.

Related: [insight.md](insight.md) "Charge inattentive teams more" (2026-11-16)
covers pricing logic for inattentive teams in more detail.

## The line

| Category | Meaning | Examples |
|---|---|---|
| Allowed | Hardball, but within the rules | High prices on scarce paths, slowing rivals' company traffic (R10), letting auto-renewal run |
| Banned | A rule names it | Payments far from metered value (R33), announcing what we will not carry (R23), scripting the site (R34) |
| Not doing | Within the game, but deceptive toward another team | An agreement whose `reads` misdescribe its `settle` code; hiding charges in logic we expect them not to run |

Anything in the last two rows does not get built.

Staff guidance (2026-11-17): the team reports a TA said in class that "shady
deals" are allowed and that top teams use them. Find the Ed post before
relying on it; R31 says rule changes are announced on Ed. Until then, the R33
row stands as written.

## Real-world playbooks mapped to the rules

| Playbook | Game version | Rule | Category |
|---|---|---|---|
| Chokepoint / toll bridge | Price a path we control up to the other team's Tier-1 alternative (`tier1_fee_per_mb` each way) | R3, R11, R32 | Allowed |
| Throttling rivals | Slow other ASes' company traffic into our homes to lower their q²; costs our home revenue, shows on their meters | R10 | Allowed |
| Subscription traps | Agreements renew automatically unless declined before the cutoff | R19 | Allowed |
| Fine print | Custom settlement program with complex logic; `cap` and test-reading payments are still shown to the signer | R16, R18 | Allowed only if `reads` are accurate |
| Hoarding assets | Buy hardware partly to keep it from a neighbour; credits are worth nothing at the end | R14, R32 | Allowed |
| Denial bidding | Outbid a neighbour on a scarce lot to keep it from them; bids are public (R32) | R32 | Allowed |
| Scalping | Win a lot, then sell it to the team that needs it for credits | R32 | Allowed (credits only, never dollars or via an agreement) |
| Joint-bid lock-in | Joint bid files run to season end and cannot be declined; the payment rule decides who pays each round | Round 3 update §4 | Allowed only if `reads` are accurate |
| Cartels | Coordinate prices in chat; binds no one unless signed | R15 | Allowed |
| Round-tripping | Agreements that only move money | R33 | Banned |
| Overpromising | Announce routes we will not carry | R23 | Banned |
| Gaming the platform | Automate the website, reach other ASes outside the game | R34 | Banned |

## Mechanics that bound every entry

- **Cap is enforced outside the program.** The simulator clamps each party's
  payment to its signed per-round `cap`, whatever `settle` returns
  ([a4-api-guide.md](../docs/a4-api-guide.md) section 4; R16). `out.state`
  can defer charges, but each round is still clamped.
- **R33 review.** Each round, agreements whose payments are far from the value
  of the traffic they metered are flagged and can be reversed. Low traffic plus
  a large payment is the flag pattern.
- **Term limit.** At most `agreements.max_term_rounds` (3) per term; either
  side can decline renewal after any round's results.
- **Par baseline.** Score is measured against the reference agreements (R12),
  so a tactic only helps if it beats cooperating.

## Case log

### 2026-11-17: Auction 2, World 1

- **Read API (as_of 2026-11-18T03:39:32Z):** 159 cr free, 0 held. All lots
  close Wed 2026-11-18 20:00 CT.
- **Lots where a sector-1 neighbour leads:** `network` (AS 8) leads ordinary
  cross-ring (1 unit, 39 cr, next min 43) and holds units of the content
  cache, repair crew and low-latency access lots.
- **Lot with no bids:** shared cache, 2 units, reserve 50.
- **Not visible through the API:** who owns hardware from Auction 1. The
  website map shows it; the API returns only our own items.
- **Status:** inventory only; no top prices set.

### 2026-11-16: Anycast Badgers, World 1

- **Idea:** offer a settlement that is very profitable for us, on the theory
  that they are disengaged. They accept peering in other worlds, so they are
  active enough to sign.
- **Read API (as_of 2026-11-18T03:39:32Z):**
  - They are AS 2, sector 0; we are AS 5, sector 1. They are an IXP
    neighbour, not a pass-mate.
  - They signed our zero-payment peering file No. 804
    (`w1_peer_anycast_badgers.wasm`) at 03:19:46Z. It runs from the Round 3
    cutoff (2026-11-18T04:00Z).
  - Our two earlier offers to them (138, 876) lapsed. There was no agreement
    before Round 3, so no traffic crossed between us (R3).
  - They signed Nos. 616 (W2) and 622 (W3) within minutes, which suggests
    they sign without reviewing.
- **Assessment:**
  - A high price with an accurate `reads` description is allowed.
  - A deceptive `reads` description is in the "Not doing" row.
  - If there is little real traffic, any large payment matches the R33 flag
    pattern.
  - Each world's copy of an offer is signed separately (R19), so their
    behaviour in other worlds says nothing about how they will act here.
  - We have no metered traffic with them yet. Any paid deal before Round 3
    readings exist has no traffic value to defend under R33.
- **Status:** idea only; no paid offer made. Revisit after Round 3 readings.
