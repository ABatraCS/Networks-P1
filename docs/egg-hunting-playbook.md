# Egg hunting: a playbook for the next agent

Exported November 6, 2026, from the run1/run2 investigations and the accepted
Amazon bot claim. Use this as a workflow, not as the hidden grader's specification.
The goal is to find a behavior, distinguish it from plausible alternatives,
measure it reliably, and preserve the exact evidence behind a claim.

## 1. Orient before changing anything

Read these in order, following relevant links rather than reading every artifact:

1. [AGENTS.md](../AGENTS.md), the user's latest constraints, and any supplied handoff.
2. [Assignment handout](../CS356-A3-Handout-2026-10-23.pdf),
   [A3 logging API](a3-logging.md), and [limits](LIMITS.md).
3. [Submitted claims](../submissions/SUBMITTED.md) and
   [eggs left](../submissions/EGGS_LEFT.md), including actual result files.
4. Both truth runs' evidence, the relevant logger version, and the candidate's
   existing findings. Read newer corrections before trusting older rankings.
5. The [Amazon implementation notes](../examples/amazon_bot/README.md),
   [independent worlds](../worlds/amazon-bot/README.md), and
   [winning package](../runs/submit/claim-amazon-bot/README.md) as a worked example.

Start with `git status --short` and `git branch --show-current`. Preserve unrelated
work. For substantial implementation in a shared dirty checkout, use an isolated
worktree when available. Do not clean the checkout or stage everything.

The handout makes addresses unstable: ranges are reshuffled between claim runs.
The physical network stays the same. Fixed switch placement is still a scope
assumption about the observed behavior; record it explicitly. Each egg has ten
fixed claim worlds, including YES, OFF, and near misses, with other eggs on.
Repeating an unchanged claim supplies no new information. Feedback identifies
wins, not which test or assumption caused a loss.

## 2. Establish what the telemetry actually measures

For each input, record its path, hash, byte length, logger/source revision if
known, decoder revision, decoded bytes, dictionary coverage, and time coverage.
Require a complete decode before trusting downstream plots. A valid decode alone
does not prove that the logger captured every intended observation.

Write down the semantics of every counter you use:

| Question | Required distinction |
|---|---|
| Where was this counted? | Source host ingress, transit, offered host egress, or actual delivery |
| Whose traffic is it? | Individual source, host-port population, prefix, or anonymous bucket |
| What does a missing cell mean? | Held value, explicitly zero, unknown, or an incomplete record |
| What time does it describe? | Packet arrival, controller processing, measurement window, or report arrival |
| Is it exact? | Direct counter, compressed reconstruction, sampled pair, or inferred association |

Use longest-prefix matching. In Amazon, the Prime `/32` lies inside a shoppers'
`/24`; counting it as ordinary shoppers erases the useful distinction. A richer
names file cannot reconstruct identities the original logger never recorded.

Run1 and run2 have different attribution/compression details. Compare decoded
meaning, not raw customer IDs. Preserve explicit updates alongside reconstructed
held values. Check refresh boundaries, resets, startup, and the final measured
second. A 40-second simulation need not yield forty complete counter bins.

Do not equate receive counters with delivery. Cross-check suspected loss against
routes, per-port drops, capacity, ACKs, and observation coverage. A report missing
because its transport failed is not evidence that the workload stopped.

## 3. Investigate the whole behavior, including alternatives

For a named family such as Amazon, inventory every associated range and nested
host in both runs. Build a source-to-destination table with attachment switches,
observed ports, direction, protocol, and confidence in endpoint identity.
These `10.x` addresses are simulated private endpoints; customer mappings and
routes establish their roles. Public AWS ownership lookup cannot identify them.

Inspect these dimensions together:

| Dimension | Useful comparisons |
|---|---|
| Timing | Start/stop, recurrence, phase, contiguous activity, quiet-then-catch-up |
| Volume | Packets and bytes per interval, learned rate, cycle totals, load scaling |
| Size | Bytes/packet by protocol and direction; changes within the same source |
| Identity | Individual versus aggregate, nested prefixes, host/port collisions |
| Destinations | New peers, fanout, reverse traffic, same peer versus side peer |
| Transport | TCP data versus ACKs, UDP, announcements, sequence observations |
| Network | Routes, drops, utilization, keepalive delay, asymmetric symptoms |

For each surprising observation, propose at least one ordinary explanation and
one measurement artifact. Inspect the relevant simulator/logger code or construct
a small mechanism control to distinguish them. Keep raw evidence and the script
that produced each table; avoid relying on manually copied totals alone.

Examples of traps from this repository:

- Ordinary Amazon shoppers already cycle on/off. Periodicity alone is weak evidence.
- Normal Login and Fastly traffic can be steady. Constant small TCP alone does
  not identify an Amazon bot.
- Several alternating sources can make a constant aggregate. Preserve source identity.
- Hashed first-pair logs are incomplete. No observed side peer does not prove
  there is no side flow; a missing reverse pair does not prove unsolicited traffic.
- ACK imbalance may reflect compression, attribution, startup, or generator semantics.
- The simulator can assign synthetic sequence numbers to observation copies of
  planted packets. Numbered does not imply ordinary; zero/missing does not imply egg.
  See the [later audit](../runs/submit/run2/next-candidates/FINDINGS.md), which
  corrects this premise in [older odds](../runs/submit/run2/ODDS.md).
- One-second bins cannot exclude subsecond pauses or timing channels. Payload
  channels and same-size acknowledged side flows may be invisible to the logger.

State negative findings as “not observed within this coverage,” with the concrete
blind spot. Do not turn limited visibility into certainty about absence.

## 4. Turn observations into a falsifiable requirement table

Write the behavioral hypothesis in one sentence before implementing it. Amazon's
was: one individually steady TCP sender inside a customer block whose other
population remains intermittent.

Use this table in each detector README:

| Property | Run1 evidence | Run2 evidence | Detector rule | Assumption / near miss |
|---|---|---|---|---|
| Identity | Direct or inferred, with source | Direct or inferred, with source | Exact grouping/key | Alternating hosts or wrong customer |
| Timing | Observed intervals and coverage | Observed intervals and coverage | Counts, duration, consecutiveness | Phase shifts, pauses, startup |
| Rate | Measured rate and uncertainty | Measured rate and uncertainty | Relative band and rounding | Different load, quantization |
| Association | Prefix/route/peer evidence | Prefix/route/peer evidence | Relationship retained | Similar unrelated source |
| Validity | Gaps and format limits | Gaps and format limits | Unknown/overflow handling | Lost reports, collisions |

Every predicate should have a reason and a counterexample it rejects. Separate
direct evidence, inference, chosen thresholds, and published requirements.
Do not add packet size, literal IP, exact rate, suffix, peer, or ACK ratio just
because it happens to match the truth capture.

Specify temporal rules precisely: “36 total qualifying seconds” differs from
“36 consecutive qualifying seconds.” Preserve chronological order when checking
windows, even if a sorted copy supplies the median. State whether an even-length
median is lower, upper, or averaged.

Work through quantization. Amazon's integer `floor(N/20)` band is ±5% rounded
down: median 47 permits 45–49, but medians 10–19 permit no one-packet deviation.
Document that consequence; do not quietly add a minimum tolerance.

Treat boundary spill separately. A one-packet shopper bin is neither a zero bin
nor an active bin under an active threshold of five. Test phase offsets across
the full capture. Do not copy observed 22-active/14-zero counts into requirements
or assume every plausible shopper model has an 8-on/8-off cycle.

## 5. Obtain independent worlds before tuning to them

When delegation is authorized, give a fresh, low-context world author only the
assignment, raw input data, public simulator/decoder, and the user's behavioral
requirement. Withhold your detector, thresholds, findings, and existing answer
labels until the author has recorded its interpretation and test expectations.
Without delegation, preserve the same separation in your own workflow and do
not describe the resulting tests as independently authored.

Copyable task for an independent author:

> Independently investigate [behavior] using [assignment and raw inputs]. The
> supplied premise is [user requirement]. Do not read the candidate detector,
> its thresholds, prior candidate findings, or existing claim labels. Record
> direct evidence and uncertainty. Construct reproducible YES, OFF, and near-miss
> worlds, plus separately unscored exploratory cases where the expected answer
> is ambiguous. Vary addresses, rates, phase, and distracting traffic. Validate
> that the simulator accepts the worlds and that full traces actually exhibit
> the intended behavior. Produce a manifest with labels, rationales, seeds,
> scope, and reproduction commands. Do not submit a claim.

The core matrix should cover:

- YES: shuffled addresses/order, changed rates, phase shifts, another eligible
  population, and more than one qualifying instance.
- OFF: ordinary workload only, receiver-only endpoint, larger normal population.
- Near miss: wrong customer on the same switch, intermittent candidate,
  anti-phase candidate, alternating individuals, aggregate continuity, and long pause.
- Exploratory: different protocol/size, late start, subsecond gaps, a bot sharing
  an ordinary host, or all siblings steady. Keep expected values unknown when
  the hypothesis does not establish them.

Do not fix false outcomes by relabeling worlds to agree with the implementation.
If a world is malformed, repair and document its intended semantics. If scope
differs, retain the original and create an explicitly scoped variant. Amazon's
random-placement originals and matched S7 variants illustrate this distinction.

Public simulator constraints can force approximations: Amazon used disjoint
allocations inside a common `/24` because overlapping app prefixes and `/32`
apps could not model the truth contract directly. Record the approximation.
Hand-built reconstructions are hypothesis models, not recovered hidden worlds.

## 6. Build the smallest sufficient measurement path

Reuse proven infrastructure and simplify the claim logger around the requirement
table. Change the broad logger only if a needed distinction is genuinely absent.
Count in the data plane where exactness matters; punts are budgeted samples.
Choose logging placement and report transport with failure coverage in mind.

Keep record formats bounded and versioned. Include identity, timestamp/window,
coverage, and ambiguity/overflow flags. Define endianness, length, capacity,
reset behavior, and duplicate handling. Reject conflicting duplicates, malformed
records, and unknown required windows. Never silently encode unknown as zero.

Calculate worst-case log and per-call action sizes before simulation. Check the
actual claim cap and current SDK limits. Flush observations early enough to
reach the logger before the run ends. A local logger can avoid report loss for
local measurements, but that placement limits what it observes.

## 7. Validate four separate things

| Layer | Evidence required |
|---|---|
| Execution health | WASMs load; run completes; no trap, fuel exhaustion, output rejection, or log overflow |
| Measurement accuracy | Independent full-trace audit agrees with identities, flags, bins, counts, and bytes |
| Classification | Actual detector WASM matches independently labeled YES/OFF/near-miss worlds |
| Boundaries/integrity | Exact thresholds, shifted windows, unknowns, duplicates, truncation, and capacity edges |

Run representative loads (Amazon used 1.0, 1.25, 1.5), rates, seeds, and phase
offsets. Include distracting workloads and relevant competing anomalies: hidden
claim worlds retain other eggs. Easy negatives on a network with no relevant
traffic provide limited discrimination evidence.

Compare the full packet trace with the log through a separate audit path. A
second implementation of the same mistaken formula is not independent evidence.
Inspect discrepancies at the first differing packet/window. Report measurement
audit failures separately from detector-label failures.

Existing Amazon reproduction, from the repository root:

```sh
make logger-amazon-bot detector-amazon-bot
make check-amazon-bot
```

**The second command is expected to exit nonzero for the archived rule:** 60/63
labeled cases passed. The older reconstructed 4-on/12-off shopper model has only
11 active seconds and fails the chosen 12/12 rule at all three loads. Retain
those three failures. Separately, 48/48 boundary/integrity cases and four full
trace audits passed; 18 exploratory outcomes were unscored.

This detector nevertheless won Egg 12 in claim 16. That establishes the server
result for the submitted pair, not that the synthetic model was invalid or that
every threshold is necessary. Conversely, a perfect local suite never proves
the hidden classifier will accept a claim.

Do not feed old truth logs to a new incompatible parser and call that a truth
test. Distinguish retrospective evidence checks from execution on compatible logs.

## 8. Package exactly what was tested

Use `runs/submit/claim-<name>/` and preserve:

| Artifact | Purpose |
|---|---|
| `switch.wasm`, `detect.wasm`, `SHA256SUMS` | Exact candidate bytes and identity |
| `COMMIT`, optionally `BASE_COMMIT` | Source revision and provenance |
| Source archive and file checksums when needed | Exact dirty-source build inputs |
| Requirements, build output, validation report | Decision rule, commands, outcomes, known failures |
| README | Status, scope, limitations, reproduction, artifact attribution |
| `RESULT.txt` after feedback | Exact server reply and provenance/date |

Verify hashes after copying to Downloads or another requested destination. Use
distinct filenames such as `switch-amazon-bot.wasm` and `detect-amazon-bot.wasm`.
Do not rebuild over submitted binaries. Check source-archive hashes against the
archive contents, not a live tree whose documentation has subsequently changed.

Keep status explicit: prepared, locally tested, submitted, or server-confirmed.
A screenshot without binary hashes establishes the displayed outcome; identify
artifact attribution from conversation/upload context separately. Package and
validate within the requested scope; upload only when authorized. Preserve known
failures in the reviewable package rather than hiding them to make it look ready.

## 9. Close the loop after every reply

Follow [AGENTS.md](../AGENTS.md) in the same change:

1. Transcribe feedback into the corresponding `RESULT.txt`, with source and time.
   If the attempted detector is unknown, say so rather than inventing attribution.
2. Update `submissions/SUBMITTED.md` and `submissions/EGGS_LEFT.md` together.
3. For a single new egg, derive difficulty from the score delta: 4 easy, 8 medium,
   16 hard. If multiple new eggs arrive together, do not assign individual levels
   from an ambiguous combined delta.
4. Move newly won eggs from Left to Won, update claims used even on a loss, and
   add difficulty evidence. Check `4 × easy + 8 × medium + 16 × hard = score`.
5. Update candidate findings/README status without rewriting historical evidence
   or overwriting immutable package contents. A repeated screenshot is not a new claim.
6. When commit/push is requested, inspect the diff, stage explicit relevant paths,
   preserve unrelated edits even within shared ledgers, and verify the push result.

## 10. Leave a handoff another agent can execute

Include the hypothesis, evidence paths, direct-versus-inferred findings, exact
rule, unresolved alternatives, world manifests, commands, test counts/failures,
artifact hashes, submission status, and the next discriminating experiment.
Date any score or remaining-egg snapshot; the ledgers remain authoritative.

For candidate prioritization, favor the next measurement that separates plausible
explanations. Old odds are judgments, not calibrated probabilities. A failed
claim does not prove the behavior is background; a win in an unexpected category
does not establish the mechanism you originally guessed. Change direction when
new evidence warrants it, and preserve enough provenance for the next agent to
understand why.
