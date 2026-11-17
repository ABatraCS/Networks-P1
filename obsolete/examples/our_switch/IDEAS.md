# our_switch — ideas

Plan disposition: [consolidated retired plans](../../plans.md).

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../../README.md).

Ideas we have discussed and not adopted. DESIGN.md records what was decided and why;
this file holds the options, so the reasoning is not lost before we choose. Nothing
here is implemented unless DESIGN.md says so.

---

## 1. Discrete Classification Algorithm

**The idea.** Sort customers into a small, fixed set of *archetypes*, and give each
archetype its own queue and its own treatment: depth, weight, drop policy. The
switch decides which archetype a customer belongs to, and the archetype decides
everything else. That is the alternative to a *continuous* algorithm, where one rule
(per-flow fair queueing, say) treats every customer the same way and differences
in behaviour fall out of the traffic itself.

### Archetypes that fit our customers

| archetype | example customers | what it needs | natural treatment |
|---|---|---|---|
| low-latency, low-volume | Jane Street, Fortnite | everything it asks for, with little delay | shallow queue, served first or with a large weight, rate-capped so it cannot grow into a hog |
| steady, rate-bound | Netflix | its fair share, steadily | queue sized to about one BDP of its share |
| bursty | Amazon | its share soon after a burst starts | headroom held back, or reclaimed quickly when its drops appear |
| bulk, takes leftovers | Steam | whatever is left over | lowest weight or a "scavenger" class, deep enough not to sawtooth if AIMD |

The congestion control splits these again. AIMD and rate-matching must never share
a queue (handout), and they want different depths: rate-matching keeps about one BDP
standing whatever you give it, so more buffer is only delay; AIMD needs about one BDP
of its share or it falls below it after every halving.

### This is what industry mostly does

- **DiffServ** marks each packet with a class and gives each class a per-hop
  behaviour: Expedited Forwarding for low latency (RFC 3246), Assured Forwarding for
  guaranteed rates (RFC 2597), default best effort, and a Lower-Effort "scavenger"
  class for bulk (RFC 8622).
- **RFC 4594** catalogues about a dozen service classes — telephony, real-time
  interactive (games), streaming, low-latency data (trading-like), high-throughput
  data — which reads almost like the handout's customer table.
- **Cisco LLQ/CBWFQ**: one strict-priority queue for latency-sensitive traffic, policed
  to a rate, plus weighted fair queues per class.
- **Mobile networks** (4G QCI, 5G 5QI): standardised classes with target delay and loss.
- **Why classes and not per-customer queues:** switch chips have about 8 queues per
  port, so per-flow queues are impossible in a core. Our simulator gives 16, which is
  why one queue per customer works for us today.
- **L4S** (RFC 9330–9332) is the closest match to our problem. It keeps two queues,
  one for classic loss-based senders and one for "scalable" senders, because each kind
  needs a different queue and sharing one starves a kind. It sorts by a mark the
  sender sets; we would have to sort by observation.

The continuous alternative, for contrast: **FQ-CoDel** (RFC 8290) gives every flow its
own queue and serves *sparse* flows first, so a low-volume flow gets low delay from
its behaviour alone, with no classification. **CAKE** combines a few DiffServ classes
with per-flow fairness inside each. Most real deployments blend the two: a priority
class for small latency-sensitive traffic, fair queueing for the rest, a scavenger
class for bulk.

### How each treatment interacts with AIMD and rate-matching

AIMD obeys drops; rate-matching obeys service (it sends 1.25x what it was recently
delivered, and one drop changes almost nothing).

| treatment | AIMD | rate-matching |
|---|---|---|
| early drop (RED, CoDel, a drop line) | works: it slows before the queue fills | mostly wasted; the cap and the service rate are the only real controls |
| strict-priority class | climbs until it loses, can starve lower classes | climbs with every packet served, can starve lower classes |
| scavenger class | leftover capacity moves, so it sees frequent drops and sawtooths | tracks the leftover rate smoothly — a good fit |
| burst headroom | restarts at full rate; a shallow queue drops and halves it early | restarts at its initial rate, then settles to its service |

A strict class always needs a rate cap (industry polices it). In our simulator the DRR
weight is that cap.

### Why it matters more in Assignment 3

In A2 the contract tells us each customer's sender type and rate, so a classifier is
a lookup. In A3 the contract is gone: the handout says the switch "will have to watch
each customer's traffic, decide from that how the customer behaves, and choose its
queue while it is still not sure." The archetype has to be *inferred*.

**The one signal we get is per-queue drop counts, and they are enough to tell the two
sender types apart** — as long as each customer has its own queue. Measured on
`a2p1-ring-020` at x1 (current build), from the exact drop times in the run log:

| customer | type | drops | pattern |
|---|---|---|---|
| Netflix | AIMD | 354 | about 4 drops over about 36 ms (3 consecutive ticks), then about 370 ms (about 30 ticks) of none |
| Steam | rate-matching | 284 | isolated single drops, a median of about 45 ms apart, clustered after each AIMD halving |
| Amazon | rate-matching | 223 | only around burst starts |

Two seconds of it, one character per ~12 ms timer tick (`.` = no drops):

```
Steam (rate-match)     .1.........................1.1..1..1...1....1..............................1..1........1....
Netflix (AIMD)         .............111.......................................111.............................11.1...
```

The ~12 ms timer is fine-grained enough: drop counts are deltas since the last timer,
so nothing is missed, and both signatures span several ticks. A 100 ms window still
separates them, just less cleanly; 500 ms (what `load_report` uses) mostly loses the
shape.

### Open questions

- **How many archetypes?** Two (by sender type) is what the handout forces; four (the
  table above) matches the applications; per-customer is what we have now.
- **Classify on what?** The contract (A2 only), drop signatures, or both with the
  contract as a prior to check the inference against.
- **When to commit to a class?** A customer that never drops cannot be classified
  from drops, but it also does not need to be: it is getting what it asks for.
  Until a customer drops, a neutral queue may be the right default.
- **What if the guess is wrong?** Moving a customer between queues resets the DRR
  deficits on that port and lands 2 ms later; reclassifying too eagerly oscillates.
- **The misbehaving customer** the handout promises for A3: one that ignores drops
  entirely would look like rate-matching, and would need a cap rather than a class.

### Reading

- RFC 4594, Configuration Guidelines for DiffServ Service Classes — the archetype catalogue.
- RFC 3246 (EF), RFC 2597 (AF), RFC 8622 (Lower-Effort PHB).
- RFC 9330, L4S architecture, sections 1–2: why classic and scalable senders get separate queues.
- RFC 8290, FQ-CoDel, section 1.3: the sparse-flow optimisation (the continuous alternative).
- Høiland-Jørgensen et al., "Piece of CAKE", IEEE LANMAN 2018.
- Cardwell et al., "BBR: Congestion-Based Congestion Control", ACM Queue 2016 — why a rate-matching sender keeps a standing queue.
