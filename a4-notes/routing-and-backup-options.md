# What the platform already allows: route choice, backups, agreements

Written 2026-12-03 after the professor's reply to our Ed draft:

> The main thing I'm getting is to make agreements programmatic so the
> overhead of clicking stuff is minimized. And maybe have a class on possible
> strategies. It should have been possible to pick routes etc even now,
> depending on how you engineer your AS. And to have multiple backups too.

He is right about route choice (in part) and multiple backups. Nothing below
is built or decided; the team picks.

## 1. Multiple backups: allowed, and we already offer two

- The platform allows **one backup per pair of ASes, and any number of
  sellers** (`src/a4/mod.rs:351`). With three sellers, our switch gets three
  backup routes.
- We already offered W1 two backups (network and Stray Lanterns, unsigned).
  The Round 5 plan also had two in W4 (boneless and Anycast Owls).
- **The gap is in our switch.** All backup routes get the same score in
  `exit_rank` (`examples/a4_switch/src/lib.rs:75`), and `router::table` breaks
  the tie on the lower switch, then the lower port. So one seller carries
  everything. There is no preference ("network first") and no loop guard.

### Splitting traffic across two backups

- When our crossing is down, the platform offers each seller's route **for
  each of our address blocks**. `router::table`
  (`examples/a4_switch/src/router.rs:194`) picks an exit for each block
  separately.
- So a change in the exit ranking could hand blocks to different sellers:
  - Calls and Trading to one seller, Web and Video to the other;
  - west-town blocks to one, east-town blocks to the other;
  - the costly classes to the cheaper seller (our backup files price by class:
    Web/Video $0.60, Calls $15, Trading $4 per on-time Mb).
- **Limits:**
  - A sector's two backup sellers share the other pass. But in each round's
    failures every failed pass is in a different sector
    (`Round-3-update-agent-pickup.md`, section 1), so when our pass fails
    the other one stays up. What can take a seller out while our crossing
    is down is the one lone crossing failure or IXP-port failure a world
    gets each round, so splitting mostly spreads the load.
  - Backup covers only our crossing. In the IXP-port failure (every IXP
    link of one hub down for 3 s), backup doesn't help.
  - It matters only where two backups are signed.

## 2. Picking routes: per class is possible at the link level

There are two layers:

| Layer | What it chooses | Per class? |
|---|---|---|
| Routing policy (`rank`) | One neighbour per destination AS, before the round | No: the same neighbour for every class |
| Switch (`router::table`) | One exit for each address block: which link to that neighbour, or the Tier-1 | **Yes**, because each block carries one class |

Every AS's blocks are split by class (`worlds/practice/full.toml`):

| Block | What it is | Class |
|---|---|---|
| `.1`, `.2`, `.3` | west-town homes | Web, Video, Calls |
| `.129`, `.130`, `.131` | east-town homes | Web, Video, Calls |
| `.17`, `.18`, `.19` | companies | Web, Video, Calls |
| `.32` | Jane Street (west hub) | Trading |

- **Possible today, no pipeline change:** for each class, choose which link to
  the chosen neighbour to use (near hub or far hub), or the Tier-1. For
  example, keep Trading on the lowest-latency link and move Web and Video to
  the other one.
- **Not possible:** sending Trading to a *different neighbour* than the other
  classes. The switch gets only the routes through the neighbour the policy
  chose (`src/a4/mod.rs`, the `offer` closure filters by the chosen
  neighbour).
- **Value unknown.** Jane Street's q (our on-time share, which sets our cut of
  the Jane Street contract) was 0.23–0.46 in every world in Round 5, worth
  $25–291 a round per world ([lost-utility-r5.md](lost-utility-r5.md)). A guess,
  not measured: most of that is which neighbour and path the traffic takes,
  which link choice can't change. A replay check on where Round 5 Trading
  went late would show how much link choice could recover.

## 3. Programmatic agreements: what cuts clicks today

Every click is still a person's (R34). These reduce how many clicks are
needed:

| Lever | Effect | Our use so far |
|---|---|---|
| 3-round terms (`max_term_rounds: 3`) | One signature covers 3 rounds; renewal is automatic | Most of our files are 1 round, renewing |
| One file in place of two: transit with a free allowance instead of peering plus transit | Avoids the one-label-per-pair trap, and there's one file to sign | 123455 #1544 (first 100 Mb free); our sell files |
| Club files (2–4 parties, several links in one file; `examples/agreements/club`) | One upload replaces up to 3 bilateral peerings; each party still signs once | Never used |
| Rules that keep state between rounds (`examples/agreements/ramp`) | Price changes over time without a new offer | Never used |

The free allowance is still a workaround: the meter can't tell which
destination a Mb went to, so it only approximates "peering for their own
routes, transit for the rest".

## 4. Why our notes said "not possible"

- The claim was in this session's notes: "one route per destination, not per
  class" in [round-6-open-items.md](round-6-open-items.md), and the same point
  in the Ed draft. It mixed up the policy (one neighbour per destination) with
  the switch (one exit per block, and blocks are per class). Corrected
  2026-12-03.
- Older notes didn't claim it was impossible.
  [shared-cache-traffic.md](shared-cache-traffic.md) says our pipeline routes
  on destination only; that describes our build, not a platform limit.
- "Lower port wins" for backups is our tie-break, not a game rule.

## 5. Ed draft changes

- **Keep:** the world id bullet (still impossible today); the label bullet,
  noting the free-allowance workaround; labels in the read API; readings split
  by destination.
- **Narrow:** the route-per-class bullet to "per class across *different
  neighbours*".
- **Drop:** the backup bullet. The live game fixed both-direction backup from
  Round 3.

## 6. Open choices (for the team)

| Option | Work | Pays when |
|---|---|---|
| Backup split and preference across sellers, plus loop guard | Exit-ranking change; test with the landslide failure file and two backup agreements in a practice world | Two backups are signed in a world (W1: network and Stray Lanterns, offered 2026-12-02) |
| Per-class link choice (Trading on the lowest-latency link) | Exit-ranking change keyed on the block's class. W3 has low-latency access, and the Round 3 update says the starter gained little from it "because it does not route by delay" | Unknown until the replay check |
| Replay check: where Round 5 Trading went late | Offline, from `runs/*-r5.*` | Decides whether per-class link choice is worth building |
| Agreement levers (3-round terms, club files) | New files; a person uploads and partners sign | Fewer signatures each round |

## 7. Telling W3 from W4 (shared AS13 seat)

Checked 2026-12-03 against the Round 6 logs (`runs/log-w3-r6.log`,
`runs/log-w4-r6.log`, decoded with `a4_diary`, `ports.csv`).

### The switch can tell, for certain

At start-up every switch gets `input.a4.borders`: every border port with its
neighbour's AS and label. The two worlds differ in hardware other teams
installed, which stays for the season:

| | W3 (AS13) | W4 (AS13) |
|---|---|---|
| Cross-ring landing at our IXP | AS3 (123455), port 132:10 | AS30 (LAN Lords), port 131:10 |
| Labels in Round 6 | every neighbour `peer` (AS3 too, while #1060 runs) | AS17 GPT 1 and AS30 LAN Lords `provider`; AS19 123455 `customer`; the rest `peer` |

So `borders` contains AS3 only in W3 and AS30 only in W4. W1 (AS5) and W2
(AS29) are told apart by `as_id`.

### The routing policy can't, except on some calls

`rank` and `announce` run on a fresh instance with only `as_id`, `dest`,
`route`, `to` and `to_rel`. The switch's knowledge doesn't reach them. A call
shows its world only when it involves one of these:

- neighbour AS3 (W3) or AS30 (W4);
- AS17 labelled provider (W4) or peer (W3);
- AS19 labelled customer (W4) or peer (W3).

For a call like "announce peer AS11's route to AS9", W3 and W4 look
identical. That's the leak.

### What that allows, by leaking AS

The leak: the W4 buyer lines in `examples/a4_switch/signed.txt` make W3's
AS9 (Claude 2), AS10 (Anycast Badgers) and AS19 (spatulameow) customers too.
In Round 6 they sent **155 Mb** through us in W3 (border report, "announced"
column, their direction only; the other direction isn't separable there).

| AS | W4 label now | Fix | When | Cost |
|---|---|---|---|---|
| AS19 (W4 123455, W3 spatulameow) | customer | Let the AS19 line count only when the label is customer: `buyer()` in `policy.rs` accepts customer or peer today | Next upload | None found: W4 123455 keeps the buyer pricing rules |
| AS10 (W4 Bmobile, W3 Anycast Badgers) | peer (#594 beside #1540) | Decline #594's renewal (1 round) before the Round 7 cutoff; Bmobile becomes customer, then gate the line as for AS19 | Round 7 | If Bmobile later drops #1540, there is no peering left to fall back on |
| AS9 (W4 GPT 2, W3 Claude 2) | peer (#813, 3-round, runs R6–R8) | Labels can't fix it before Round 9. Option: a W3-only filter in the switch (it knows the world) that drops or slow-queues transit to and from Claude 2 that no buyer pays for | Next upload | Since Round 6 this counts as blackholing (drop) or throttling (slow queue): legal, but it shows in Claude 2's border report under our name. Pipeline budget unchecked |

## 8. From the strategy notes (`a4-strategy-notes.pdf`) and the Round 6 border reports

- **New since the Round 6 cutoff:** dumping, blackholing and throttling are
  legal, and each shows in the other team's border report. There is now a
  border report every round (`runs/border-wN-r6.csv`).
- **Round 6 check 1 (dumping):** `unannounced` is 0 on every row in all four
  worlds, in both directions.
- **Check 2 (our traffic lost inside a neighbour), share of what we handed
  it:**

  | World | Neighbour | Lost inside |
  |---|---|---|
  | W2 | GPT 1 | 32% of 240 Mb (the 41% loss again) |
  | W3 | Network Champions | 38% of 178 Mb |
  | W1 | Network Champions | 13% of 398 Mb |
  | W3 | Claude 2 | 14% |
  | W3 | Anycast Badgers | 14% |

- **Check 3 (slow inside):** W1 123455 held our Video 139 ms against 51 ms
  for everyone else's. W2 and W3 123455 held it ~16–20 ms longer than
  others'.
- **W4 LAN Lords** now carries 146 Mb of ours (15 Mb in Round 5), so
  declining #1101 opened their routes.
- **The notes recommend a border filter** (drop traffic for destinations we
  never announced to that neighbour). We have none. Since the switch knows the
  world, a filter would be correct per world.
- **Moves we could make (team's call):**
  - *Dumping:* `tier1.rs` drops Web/Video/Trading whose only route is the
    Tier-1 (293 Mb in W4, Round 5). Handing that to a peer instead is now
    legal, but a peer with a filter drops it, and it shows as `unannounced`
    in their report.
  - *Throttling:* transit we carry unpaid could go in our lowest queue.
- **The notes' biggest-money items** match our gaps: Trading q (average 0.40;
  the notes say rank short, fast routes for Calls/Trading destinations) and
  Tier-1 Mb.
