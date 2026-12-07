# Agreement traffic: Ev column (design)

## Intent

Judge whether each agreement pays for itself once the business it carries
is counted. For each row of the Agreement traffic tab (one neighbour link,
one world and round), Ev is the net dollars of every flow that crossed
that link, booked end to end: the link's own settlement plus everything
else that same flow earned or cost us elsewhere. Example: a flow from a
transit buyer through us to LAN Lords credits the buyer's payment on its
own link to the LAN Lords row as well.

## Goals

- An "Ev" column on every row that has a replay, with its parts:
  this link's settlement, other links' settlements (transit income from
  buyers, payments to providers), Tier-1 fee, home pay, company income.
- A page note saying what Ev is and is not.

## Non-goals and anti-goals

- Not a counterfactual: Ev does not say what we would lose without the
  agreement (home pay on a peering link would mostly still arrive over
  the Tier-1 at $1.50/Mb).
- Rows overlap by design: a transit flow counts in the buyer's row and in
  its exit link's row, so the column does not sum to utility. The page
  must not suggest it does.
- No per-agreement split on a link with two agreements (unchanged).

## Constraints

- Replays exist for R4 and R5 (all worlds) and R6 (W2–W4). Rounds
  without one show "no replay" in the column.
- Statements settle per neighbour per round; meter readings give on-time
  shares per link, direction and class, end to end, not per destination.

## Approaches

1. **Trace each packet's path in the existing replay pass (picked).**
   Entry (a neighbour link or our own app) and exit (a neighbour link,
   delivery to our own app, or dropped) per packet; money per path.
2. Link-level estimate from the current per-link split. Rejected: it
   cannot tell which buyer's link a transit flow used, so it cannot
   credit transit income to the right row.
3. Rust decoder in `tools/a4_replay`. Rejected, as in the original tab
   design: a second path and a build step for no gain.

## Decided

- **Settlements [claude]:** each link's settled dollars (statement
  `paid_by` minus `paid_to` for that neighbour) are spread evenly over
  the replay Mb that crossed that link in both directions, so a link's
  shares sum to its statement line. The Tier-1 is a link like the others
  whose settled amount is minus the statement's `tier1_fee`.
- **Home pay [claude]:** a flow with one of our homes at an end earns
  Mb × on-time share × `classes[].home_price_per_mb`. The on-time share
  is the round's readings for the border link it crossed, in its
  direction and class.
- **Company income [user: option b]:** each of our companies' round
  income (statement `companies`) is spread over that company's on-time
  Mb through our AS: income / (q × all of that company's Mb in the
  replay, inside and across the border), with q from the statement. A
  flow with our company at an end earns Mb × on-time share × that rate.
- **Ev of a row** = the sum, over packets that crossed that link at least
  once, of each packet's whole path money: every border leg's settlement
  share, plus its home pay or company income. A packet crossing the same
  link twice is counted once in the row, with both legs.

## Left to the builder

- Extending `border_mix` versus a second function over the same pass, and
  the cache key.
- Layout of the column: total as a coloured money pill like "Settled",
  with the parts in an expandable details list.
- Round-level versus per-epoch on-time shares (round-level is enough).
- Tests: synthetic jsonl fixtures in `tools/site/test_agreement_traffic.py`
  (buyer → us → provider credits buyer income to the provider row; home
  pay uses the link's on-time share; settlements sum to the statement),
  written first.
