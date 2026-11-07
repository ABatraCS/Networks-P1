# Can the run3 logs answer the remaining egg questions?

Reviewed 2026-11-07 against logger `e38d4d1`, test checkpoint `1f070c1`, and
WASM `d589bd6c7adb807272c9456622b840455968cf92fa754cf084fd3c7aebacf628`.

**Yes for several observations; not yet for every proposed distinction.**
The three new replay failures do not make all their data unusable. Missing pair
identity, missing final counters, inadequate time resolution and missing
protocol/ACK distinctions are different limitations.

The current root-workspace submission ledger records **11 wins / 108 points,
9 eggs left (1 easy, 5 medium, 3 hard), 14 claims remaining**. These leads are
not nine identified eggs. No claim or hidden truth run was performed here.
C7's broad UDP claim and C11/C12's camera/link claims won nothing. C15's artifact
is unresolved in the ledger; a candidate document's guess that it was Fortnite
must not be promoted to a confirmed result. Amazon, Netflix side-channel,
Mapper, Login and the recorded physical wins are already claimed.

## What we can read from the actual collector bytes

The accompanying [JSON extraction](results/2026-11-07-egg-observability.json)
comes from fresh decoding of saved `.team` files after checking their audit
SHA256s. It does not read packet-oracle events. Fixture addresses below label
known synthetic subjects, not proposed hidden-run detector keys.

### Timed UDP / DDoS: destination and volume survive; exact fan-in does not

In `late-flood`, despite **0/32 UDP pairs** in the inventory, the log retains:

- Exact destination **10.253.1.8**, recorded at source switch S0.
- All **32 source IPs** mapped to the flood's S0 p101 attachment.
- Basic ingress **35,001 packets / 4,480,000 bytes** by 39 s. The fixture has
  35,000 128-byte data packets plus one zero-byte announcement.
- Destination cumulative counts **2,495 / 22,495 / 34,991 / 34,991** at the
  approximately 16 / 24 / 32 / 39 s snapshots. Thus [16,24) contains exactly
  **20,000 tracked packets**, or 2,500/s over that eight-second difference.
- Nine data packets precede effective destination tracking; the missing
  attribution is not nine network drops. The basic counter retains the volume.

This is enough to identify a destination and its large volume increase. Basic
4-second samples bracket the onset in (12,16] and cessation in (28,32]; they do
not independently recover exact 15 s and 29 s edges. The receiver host-port
counter also records 35,001 offers, but offers do not prove host delivery.

**Limit:** 32 sources on the attachment plus one busy destination is not a
recorded association between each source and that destination. Another stream
on the same attachment could account for some source mappings. Destination
counters aggregate protocols, so they also cannot prove those packets were UDP
when the relevant class-bearing pairs are missing. The fixture definition tells
us UDP; a future hidden run needs logged evidence. Exact fan-in/distinct sources
per destination still needs late pair retention or a dedicated association
summary if that is the behavior we want to claim. Do not restore an assumed
Fastly IP from the old conversation; the current counters can discover the IP.

### Vault / repeated sequences: a strong observable, with a missing TCP control

The numbered late-flood echo control records **70,001 basic packets** and
**34,999 equal-to-highest sequence observations**, versus 35,001 packets and zero
equals without echo. Ignoring the fixture's announcement, the repeat fraction
is approximately 50%; sequence zero is intentionally excluded. These are
collector-visible repeat counters, not just oracle observations.

This verifies that an echo remains recognizable with rotating source addresses.
The logger groups sequence state by physical app ingress, correctly avoiding a
new sequence stream for every changing destination. However, equal-to-highest
is not an inventory of all duplicated sequence numbers, does not include seq0,
and is not keyed by protocol. Mixed independent sequence streams sharing an
attachment can interfere. Basic packet totals include ACKs/other eligible traffic;
a repeat fraction from those totals is cleanest for an isolated data sender.

**Follow-up:** [eight focused TCP controls](DECISIONS.md) now exercise echo, loss
and delayed ACKs, including counterexamples to a universal repeat threshold.
The base world named `Vault` is a plain Netflix-preset TCP flow,
with no `echo=true`. It produces **4,097 basic packets and zero repeats** here.
That is a negative model, not evidence against the real Vault hypothesis.
These isolated controls validate the recording and expose interpretation limits;
a heavy mixed-traffic TCP echo/reordering matrix is still needed for a release.
The historical claim lead is repeated seq0 evidence; these tests establish a
way to confirm later repeats, not that the hidden Vault actually emits them.

### Fortnite: quiet histories work; catch-up remains untested

Current `heavy-mixed` preserves **390 valid 100 ms bins** for S0 p101, including
seven nine-bin quiet stretches at [4.0,4.9), [9.0,9.9), ..., [34.0,34.9).
This is the added UDP on/off+echo app, not the hidden Fortnite player.
The rate before and after the gaps returns to the same level; it does not
reproduce a quiet interval whose missing volume is recovered in an excess burst.

The inherited base world's `Fortnite player` is configured as a timed 15–30 s
UDP flood. Its name does not make this a test of the truth2 player pattern.
The current tests demonstrate pause selection, valid coverage and bounded
logarithmic counts; the older shifted/short-pause controls test trigger timing.
They do not yet distinguish the real lead's pause-and-catch-up from ordinary
on/off, an extra scheduled burst, packet duplication or a mixture of hosts.

With a single-source app attachment, the saved bins can measure quiet duration,
restart excess and approximate cycle-volume conservation. Compare logarithmic
lower/upper bounds, not invented exact counts. With multiple hosts on that same
attachment, a quiet player can be masked by the others; a source-port map cannot
split the aggregate bins afterward. A true catch-up positive and matched
non-recovery negative are the highest-value next controls for this lead.

### Cam-A / Cam-B: both sides are visible; long-period and causal claims need more

In the current camera-competition replay, both reserved cameras have all 100
valid bins in both observation directions during [15,25):

| Camera attachment | Emission packets | Receiver-side offers | Emission minus offers |
|---|---:|---:|---:|
| Cam-B, S6 p101 | 1,230 | 1,147 | 83 |
| Cam-A, S6 p102 | 1,560–1,620 | 1,345–1,350 | 210–275 |

Ranges reflect logarithmic encoding. S6 p2 reports **338 customer drops** in
seconds 15–24. These drops belong to the shared link, not individually to either
camera; interval boundaries and other traffic also prevent assigning every
difference to a drop. Receiver-side values are host-queue offers, not delivery.
All source bins are nonzero in this model. It does not reproduce truth2's
strong synchronized burst pattern or its severe one-camera deficit.

The data can compare source emission, peer-side offers and one-second drop
context, and show sustained sending during adverse delivery conditions.
**A ten-second per-IP sample cannot establish a 19-second per-IP repetition.**
Whole-run one-second DROPS can still show a repeated shared-link pattern; that
is weaker than observing each camera's cycle. No separate per-camera ACK or
queue occupancy trace exists. To test "doesn't react to loss," use otherwise
matched responsive versus nonresponsive camera models, with burst phase changes;
a persistent deficit alone is not a new claim after C11/C12's failures.

### High TTL and nonzero transport ports

The current heavy replay has positive high-TTL observations: for example S3
p103 records **40 arrivals >64 and zero >66**, while p105 records **118 in both
threshold counters**. The real-harness boundary replay is separately recorded
in TEST_RUNS.md. These measurements can flag a source attachment and follow its
high-TTL observations through the network. They do not record the exact TTL or
identify which source on a shared attachment supplied it. Read source ingress
first rather than interpreting path-decremented TTL at arbitrary transit ports.

All nonzero-transport-port rows in these four replays are zero. Native tests
exercise source-only, destination-only and both-set cases, physical port zero,
and absent egress; these replays are not an end-to-end positive port fixture.
The logger counts packets with either transport port nonzero at each physical
interface/direction. It **does not preserve the port-number set** or distinguish
which of the two fields was nonzero. This answers "are ports used?" when the
final interface report arrives, but not "which service port?". Missing reports
are unknown, never evidence of all-zero ports.

### Sync, Steam and missing ACKs

- **Sync:** basic samples show only the startup announcement through 16 s, two
  cumulative packets at 20 s, then increments of 47 and 41 packets per four
  seconds for the two modeled apps. This shows a delayed data start. Sampling at
  the same four-second cadence as the proposed cycle aliases its structure:
  one second on/three off and a smooth equal-average stream can look alike.
  The model deliberately configures `start_ms=19990`; it does not discover a
  new delayed-start mechanism or distinguish support traffic for the won flap.
- **Steam:** four-second totals would show a sustained large burst if present,
  but smear its precise edges and cannot provide per-second route/load context.
  The app named Steam in this baseline is constant-rate; the separate high-rate
  burst is configured on another app (Cam-A's peer, ID127). Therefore the named
  Steam trace cannot validate the specific truth2 Steam pattern. Do not mistake
  aggregate load similarity for faithful customer-level modeling.
- **No ACKs from services:** this profile has no separate ACK-volume series.
  Basic and destination totals mix data and ACKs; an inventory ACK class only
  establishes a sampled identity, and missing pairs do not establish absence.
  This lead needs additional class-specific counters or the older logger.
  Even with ACK counters, unnumbered replies may legitimately elicit no ACK:
  an imbalance alone is not packet loss or an egg.

## What to do before spending the last truth run

1. Validate **Vault TCP echo versus retransmission** and **Fortnite true catch-up
   versus plain on/off** using the collector output, not just generator/oracle
   labels. Add mixed-source controls for the per-attachment aggregation risk.
2. Fix or recover **final report delivery**. Destination volume remains useful
   before 39 s, but the dictionary-pressure case loses S1 interfaces/timing/End
   and much of S2's final destination snapshot. TTL/nonzero-port discovery is
   especially exposed because its interface summaries are final-only.
3. Decide whether **exact UDP fan-in**, **19-second per-camera recurrence**, or
   **separate ACK accounting** is needed for the chosen leads. Those require
   explicit recording changes; decoding the present output cannot create them.
4. Keep claim interpretation separate from the local test hypotheses. The A3
   handout reshuffles customer prefixes and tests on/off/near-miss worlds with
   other eggs present. Passing these controlled models is not an egg win.

The screenshot's table/hashmap bypass, disabling LINKS and latency filtering
are implementation/budget choices, not independent remaining egg hypotheses.
This review makes no logging-policy changes and submits nothing.

## Reproduction and supporting records

```sh
python3 scripts/run3-egg-observability.py > worlds/run3-validation/results/2026-11-07-egg-observability.json
```

- [Test runs and exact artifact results](../../examples/our_logger/TEST_RUNS.md)
- [Current logging design](../../docs/superpowers/specs/2026-11-06-run3-egg-logging-design.md)
- [Independent audit results](results/2026-11-07-expanded-challenges.json)
- [Historical candidate evidence](../../submissions/egg-hunt-nov6/CANDIDATES.md)
- Root-checkout local evidence also consulted: `runs/submit/run2/next-candidates/FINDINGS.md`,
  `CAMERA_FINDINGS.md`, `udp-port-analysis/FINDINGS.md`, and the current dirty
  submission ledger. Those local notes and claim bookkeeping were not modified.
