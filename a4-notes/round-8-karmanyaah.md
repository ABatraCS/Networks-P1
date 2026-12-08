# Karmanyaah: Round 8 switch build, tonight

**Upload a new `switch.wasm` and see its dry run pass before 22:00 CT (Mon Dec 7).** Aim
for 21:30, since dry runs queue. It has five World 1 changes (A to E) and must be one build,
because each upload replaces the last. Nothing is applied to the repo yet.

**A build with all five is ready on Arnav's machine:**
`~/Downloads/a4-switch-round8/r8-1746-abcd-farbuyers-488edb5c.wasm`. Agree which of you
uploads. It is the same program the steps in section 2 build. If you build it yourself, the
sha256 will differ, because the wasm contains build paths. Don't use the older `r8-1709-…`
build: it lacks change E.

Agreement states below are from the read API at 18:41 CT. Check the website before clicking.

## Tonight, in order

Arnav decides on agreements. Agree which of you does each click.

| When (CT) | What |
|---|---|
| Now | Check three agreements (section 1), build A to E (section 2), upload, see the dry run pass (section 4) |
| About 20:30 | W2 network: if #2054 is signed by both, add its patch, rebuild and upload again |
| About 21:00 | W2 GPT 1: if #2020 is still unsigned, withdraw it. Then Arnav signs #2014 or not |
| About 21:15 | W2 GPT 1: decline #1273's renewal. If no new file is signed, ask Arnav first |
| By 21:30 | W3 123455: sign #2021 and decline #1544's renewal, or leave both alone |
| After 21:50 | W1: withdraw #2045, #2046 and #2048 if unsigned |
| 22:00 | Cutoff |

## New: we offered W1 transit to the four teams across the microwave, and Lucky Comets signed

These are the IXP 6 teams we had no agreement with. Each file charges them $0.75 for every Mb
that crosses, in either direction, up to $300 a round, for Rounds 8 and 9. There is no
on-time clause or refund.

| Team | File | State |
|---|---|---|
| Lucky Comets (AS26) | #2047 | **Signed by both**, starts in Round 8 |
| Jumbo Comets (AS21) | #2046 | Waits on them |
| dinnyrob19 (AS24) | #2045 | Waits on them |
| Packet Lanterns (AS22) | #2048 | Waits on them |

**Worth, per round (simulator, 6 seeds, on top of A to D):** +$189 (sd 12) with Lucky Comets
alone, +$796 (sd 56) if all four sign. Their other deals and their programs are guesses.

**For the switch:** this is change E in section 2. It covers all four teams, so a late
signature needs no second upload.

**By hand:** our messages say we'll take the offers down after 21:50 CT. Agree with Arnav
who withdraws the unsigned ones.

## Also before 22:00: W3 123455, sign #2021 or let #1544 renew

123455 declined our on-time file (#2015) and sent back #2021. It has signed, and the file
waits on us. #1544 is the W3 transit we buy from them today.

- **What #2021 changes:** what we send is billed only when it arrives on time. What they send
  us is still billed as it crosses. The price ($0.85 above 100 Mb free) and the cap ($800)
  stay the same, and it runs 2 rounds instead of 1.
- **Worth:** about $5 a round. Round 7 would have cost $106.49 instead of $111.72. On our
  tests it never bills more than #1544.
- **If we sign it:** decline #1544's renewal right after, before 22:00. Otherwise both bill
  us, about $218 at Round 7 volume.
- **If we don't:** let #1544 renew. With neither file we lose about $59 a round (simulator).

This needs no switch change.

## Also before 22:00: W2 GPT 1, review #2014, and decline #1273 if a new file is signed

GPT 1 declined our strict file (#2013) and sent back #2014. We answered with the refund
file, #2020. This replaces the GPT 1 steps in [round-8-todo.md](round-8-todo.md), step 1:
don't offer the refund file again. Neither new file was signed by both teams at 18:41 CT:

| File | Terms (we buy; per on-time Mb, either way) | State | Bill on R5 / R6 / R7 readings |
|---|---|---|---|
| #1273, the existing one | $0.65, cap $200 | Renews tonight unless declined | $136 / $163 / $140 |
| #2020, ours | $0.50, cap $150, $30 off if under 70% of our traffic arrives on time | Waits on GPT 1 | $74 / $95 / $78 |
| #2014, GPT 1's | $0.50, cap $150, no refund or penalty | Waits on us | $104 / $125 / $108 |

- **If either #2020 or #2014 ends up signed by both teams, decline #1273's renewal before
  22:00.** Signing a new file doesn't end #1273, and both would bill us for the same
  traffic. #2014's text says GPT 1 will decline #1273 itself, but nothing enforces that.
- **If neither is signed by about 21:15,** the plan on record is still to decline #1273. Ask
  Arnav first: in the simulator, no GPT 1 file at all is $157 to $269 a round worse than
  letting #1273 renew, and the W2 network change below needs one.
- **Never let both new files get signed.** If GPT 1 signs #2020, don't sign #2014. Withdraw
  #2020 before signing #2014.
- **Please review #2014** (terms, source and wasm, on the website) and tell Arnav what you
  think. Don't sign it yet: #2020 is cheaper and still open.
  - Already checked: the wasm's sha256 (`5043ebed…`) matches the website, and it bills the
    stated terms on our R5–R7 readings.
  - Worth a second opinion: is it better than no GPT 1 file at all? GPT 1 blames R7 failures
    for its losses, but 41%, 42% and 52% of what we handed it was late or lost in R5, R6 and
    R7. The simulator still says yes: going without costs $203 to $319 a round, or roughly
    $50 to $150 once scaled by hand to how much traffic really comes in through GPT 1
    ([counterfactual-sim.md](counterfactual-sim.md), "W2 GPT 1 counter #2014 (R8)").

This needs no switch change either.

## Also before 22:00: W2 Burst Lanterns, leave #2017 unsigned unless Arnav says otherwise

- **#2017 would have us pay them $144.** They call it a credit for a duplicate cache charge: in
  Round 6 we billed them for cache access (#1615) and transit (#1616), $400 together. It waits
  on us, and nobody has checked its wasm. Unsigned, it lapses at 22:00.
- **They also declined our W2 peering (#454),** which ends after Round 7. Their transit from us
  (#1616, $237 in Round 7) still renews.
- **Before the final upload, check that they haven't declined #1616 too.** If they have, tell
  Arnav: their buyer line and cache access should come out of the build. Otherwise this needs
  no switch change.

## Possible extra switch change: W2 network

We offered network (AS28) transit in W2 as #2054 at 18:29 CT: $0.85 per Mb above 80 Mb free,
cap $400, Rounds 8 and 9. It waits on them. Our draft message asks them to sign by 20:30 CT.
In the simulator it is worth +$258 a round (6 seeds, sd 60) with the patch below, and +$37
(sd 48) if network doesn't get GPT 1's routes.

- **Only if both teams have signed it,** add this on top of A to E, rebuild and upload again:

  ```sh
  git apply tools/cfsim/variants/w2r8-net28-gets-gpt1.patch   # make test: 186/186 on top of A to E
  ```

- **Never apply it before that.** We already peer with network in W2 (#1604), so the patch
  alone would give them our transit free.
- It also needs a GPT 1 file in force (#1273, #2020 or #2014), because it resells GPT 1's routes.
- Don't hold the A to E upload for this. Resubmitting is free.
- If they sign too late for another upload, leave the patch out tonight and add it for Round 9.

## 1. Check three agreements on the website first

| File | State | What it changes below |
|---|---|---|
| W1 #1459, 123455 buys transit from us | 123455 declined the renewal; ends after Round 7 | If they undo that or sign a new transit file, skip change B |
| W1 #2008, jknetwork buys transit from us at **$0.70** per on-time Mb, cap $200 | **Signed by both**, starts in Round 8 | Change C is now required |
| W1 #2047, Lucky Comets buys transit from us at **$0.75** for every Mb, cap $300 | **Signed by both**, starts in Round 8 | Change E should be in the build |

#2008 replaced jknetwork's $0.50 offer (#1942, withdrawn). Ignore the #1942 steps in
[round-8-todo.md](round-8-todo.md) and [round-8-open-items.md](round-8-open-items.md).

Agree with Arnav who sends 123455 the W1 message in [messages-r8.txt](messages-r8.txt).

## 2. Make the changes

Start from an up-to-date `p4-main`. Work in this order: D's merge (it needs a clean tree), A,
B, C, D's patch, E. These steps were rehearsed from a clean clone of `p4-main` at 64c26de8.

**A. Stop telling Network Champions about our buyers.** This only affects network (AS8).

```sh
git apply tools/cfsim/variants/w1r8-hide-buyers-from-nch.patch
```

- **Why:** we pay Network Champions $0.80 per on-time Mb, in both directions (#1139). In
  Round 7 they sent us about 185 Mb bound for network. network already pays its $400
  maximum (#1614), so that traffic costs us money and earns nothing. It also fills our
  microwave, which is dropping traffic and now has to carry jknetwork too (section 3).
- **What stays the same:** network still gets Network Champions' routes for what it sends,
  as #1614 promises. Our own traffic still uses Network Champions.
- **Worth:** +$151 a round in the simulator with #2008 signed (6 seeds, sd 12, all
  positive). network still pays $400 in every seed.
- **Risk:** network loses inbound traffic it gets through us today, and could decline
  #1614 before Round 9.
- **Don't** set `never_resold: true` on Network Champions instead. That also takes away
  network's outbound routes, which #1614 promises.

**B. Stop treating 123455 as a buyer.** Otherwise they get our transit and the IXP 1 cache
free over peering #420, which runs through Round 8.

- `examples/a4_switch/signed.txt`: comment out `transit w1 AS3 $0.50/Mb`.
  `tools/sync_sales.py` does not do this for you.
- `examples/a4_switch/cache_access.txt`: change `w1 123455` from `allow` to `block`.

**C. Add jknetwork's buyer line.** In `signed.txt`, uncomment the `transit w1 AS23` line and
**leave it at $0.70**. Without it, jknetwork gets Network Champions' routes, which cost us
$0.80, for $0.70. Remove only the leading `# `, or E's patch won't apply.

**D. Turn on your microwave queueing (PR #55) in `Price` mode, with the signed prices.**

```sh
git fetch origin
git merge origin/w1-microwave-queueing   # conflicts only in round-decisions.md: keep both sides
git apply tools/cfsim/variants/w1r8-pr55-signed-prices.patch
```

- **What the patch does:** sets `DEFAULT_MODE` to `Price`, cuts `PRICES` to the files that
  are signed, and updates the PR's tests and README line to match.

  | Buyer | File | Price |
  |---|---|---|
  | jknetwork (AS23), Claude 1 (AS1), boneless (AS4) | #2008, #1826, #1825 | $0.70 |
  | GPT 1 (AS25), Bmobile (AS6) | #1848, #1531 | $0.50 |
  | bevo_baddies (AS28) | #1815 | $0.20 |

  network (AS8) is left out on purpose: it is at its $400 cap, so one more Mb earns nothing.
- **Worth:** +$49 a round in the simulator on top of A, B and C (6 seeds, sd 7, all positive).
- **Risk:** bevo_baddies goes last of the buyers when the link is full. In the simulator it
  pays us $28 instead of $41, so it gets less through and could decline #1815. The website
  dry run will be this code's first.

**E. Add the four far-side buyers.** Apply it last.

```sh
git apply tools/cfsim/variants/w1r8-far-buyers.patch
```

- **Routes (`signed.txt`):** adds AS21, AS22, AS24 and AS26 at $0.75. They get our own routes,
  our peers' and our other buyers', but not Network Champions', which cost us $0.80.
- **Queueing (`PRICES` in `microwave.rs`):** puts the four level with jknetwork on the
  microwave, ahead of GPT 1 and bevo_baddies. Our own traffic still goes first. They are
  listed at $0.70, not $0.75, on purpose: $0.75 would put them ahead of jknetwork, and we
  haven't simulated that.
- **Tests:** updates the PR's queue tests to match.
- **Why all four before they sign:** an entry does nothing until that team has a file. With
  none signed, the simulator gives the same result as A to D on all 6 seeds.
- **If E is left out:** Lucky Comets is still worth +$180 instead of +$189, but they get
  Network Champions' routes at a loss to us and queue last.
- **Round 9:** the files run through Round 9, so keep E in that build too.

## 3. The W1 microwave is already full, and jknetwork adds to it

This answers C2 in your [round-8-todo.md](round-8-todo.md): where the 28% is lost.

**Where:** at switch 55, the IXP 6 end, in the queue for the link back to hub 52. That one
queue dropped 159.5 of the 160.7 Mb lost in the Round 7 replay.

**Why:** Network Champions moved onto our link. In Round 5 their traffic came in at hub 52,
over their own link to IXP 2. In Round 7 all of it came in at switch 55. Their link still
works: we sent them 326 Mb over it. Their switch picks the link, so we can't change that
from our side.

| Into switch 55, Round 7 | Offered | Dropped | What it earns us |
|---|---|---|---|
| Network Champions → network | 185 Mb | 52 Mb | Nothing: network is at its cap, and we pay $0.80 per on-time Mb |
| Network Champions → us | 189 Mb | 54 Mb | About $0.20 per Mb of home traffic ($1 less the $0.80) |
| GPT 1 (buyer) | 123 Mb | 34 Mb | $0.50 per on-time Mb, already at its $100 cap |
| bevo_baddies (buyer) | 75 Mb | 21 Mb | $0.20 per on-time Mb |

**What jknetwork changes:** #2008 pays only for on-time Mb, so every jknetwork Mb this queue
drops costs us $0.70.

**What to do tonight:**

- **Ship change A.** It takes the first row, a third of the load, off the link.
- **Ship change D with the patch, not the PR as it stands.** The price list and the mode
  decide whether it pays. Simulated on top of A, B and C (6 seeds, paired):

  | PR #55 mode | Change in our utility | jknetwork pays |
  |---|---|---|
  | Off | — | $179 |
  | `Price`, signed prices (the patch) | **+$49** (sd 7) | $188 |
  | `Price`, the PR's current list | +$5 (sd 5) | $166 |
  | `Equal` | −$30 (sd 9) | $150 |

  The PR's list has GPT 1 at $0.70 and gives $0.70 to ten teams that never signed, so their
  traffic competes with the buyers'.

**What the far-side buyers change:** they fill the link further, so the buyers already on it
get less through and pay us less. These are simulator dollars per round, already counted in
the +$189 and +$796:

| | No far-side buyer | Lucky Comets | All four |
|---|---|---|---|
| jknetwork pays us | $188 | $148 | $70 |
| GPT 1 pays us | $91 | $67 | $37 |
| bevo_baddies pays us | $28 | $19 | $11 |
| network pays us | $400 | $400 | $400 |
| We pay Network Champions | $337 | $312 | $242 |

The risk is that jknetwork, GPT 1 or bevo_baddies sees worse delivery and drops its file.
jknetwork's #2008 is for one round, so it can decline before Round 9.

## 4. Build, upload, log

```sh
make test       # 186/186 with A to E on p4-main at 64c26de8
make program    # writes submission/switch.wasm
```

1. Upload `submission/switch.wasm` and wait for the dry run to pass.
2. Add the sha256 and the dry-run result to the Round 8 section of
   [round-decisions.md](round-decisions.md).
3. Commit that with the switch changes and push, so Round 9 starts from what ran.

**The website dry run has not been done on this build.**

`make test-realistic` stops at the first failing suite, so each suite was run separately on
the A to E build. Five tests fail, and none points to a new fault:

| Suite | Failing | Why |
|---|---|---|
| `a4_cache_gate` | 1 | Expected: it wants cache traffic to reach 123455, and B blocks that |
| `a4_signed_buyers` | 2 | Also fail on plain `p4-main`: `w1_silent_falcons_transit` is missing from `submission/sell/README.md` |
| `a4_transit_realistic` | 1 | Also fails on plain `p4-main`: the LAN Lords route swap |
| `a4_diary_volume` | 1 | Fails with the same numbers on the Round 7 switch |

## Not in tonight's build

These are in [round-8-todo.md](round-8-todo.md) or
[round-8-open-items.md](round-8-open-items.md). Don't add them without asking Arnav.

- **C3, rank W2 GPT 1 lower:** no gain in the simulator with #2014 signed. It costs $100 a round
  if GPT 1 delivers well, and $2 (within noise) if it drops most of our traffic.
- **C4** (W3 Video around Network Champions), **C5** (stop announcing to 123455 in W3) and **C6**
  (rank W1 Network Champions last): not decided, and no patch exists.
- **LAN Lords' free W1 routes** (`PEER_SWAP_EXPORTS`, open item 7): deleting them was suggested
  for Round 8, but not decided.
- **Delivery-penalty files** (todo 3b): none is in the repo. They are agreements, so the build
  doesn't depend on them.

## If time runs short

- **No time to build:** upload the ready build named at the top.
- **Trouble with D after the merge:** set `DEFAULT_MODE` back to `Mode::Off` and ship the rest.
  One test (`the_shipped_default_is_price`) then fails as expected.
- **D not merged at all:** ship A, B and C, plus only the routes part of E (172/172 in
  `make test`; not simulated without D):

  ```sh
  git apply --include='examples/a4_switch/signed.txt' tools/cfsim/variants/w1r8-far-buyers.patch
  ```

- **Trouble with A:** ship the others without it.
- **No upload at all:** the Round 7 switch runs again. 123455 gets free transit and cache,
  jknetwork and Lucky Comets get Network Champions' routes at a loss to us (see C and E), and
  we miss A's saving.

## After the results

- W1 statement: #1614 should still pay $400, and the #1139 bill should be below Round 7's $430.
- W1 statement: #2047 should bill Lucky Comets $0.75 for every Mb that crossed, up to $300.
  Check the same for anyone else who signed.
- W1 border report: check what Lucky Comets, jknetwork, GPT 1 and bevo_baddies lose inside us
  (Round 7: 28% for GPT 1 and bevo_baddies).
- If it is still high, a person can ask Network Champions to send our Web and Video back
  over their own link to IXP 2. Don't ask before A is live: recovering network's share
  too would raise our bill by more than it earns.
- Watch for network declining #1614, or jknetwork declining #2008, before the Round 9 cutoff
  (Wed Dec 9, 22:00 CT).

Everything else open tonight: [round-8-open-items.md](round-8-open-items.md).
