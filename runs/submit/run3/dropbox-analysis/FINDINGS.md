# Dropbox: fixed sending budgets, synchronized demand, and known link loss

Audited November 8, 2026. The 525/657 counts and simultaneous quiet windows are
real in truth3. They fit ordinary periodic demand with retries on the already-won
S11–S12 leaky link. This evidence does **not** establish another customer egg.
The two-second offset of Dropbox-2 is supported by older per-second data and
truth3's repeat timing; truth3 does not contain fine-grained emission histories
for these three sources.

## Exact observations

These are source-host ingress counters, before the first inter-switch hop.
The source mappings are directly learned in truth3. The S11 TCP pairs are also
logged there; Dropbox-2's peer association comes from the older truth pairs:

| Source | Source IP | Peer | Observed attachments |
|---|---|---|---|
| Dropbox, S11 p100 | 10.30.171.86 | 10.1.81.222 | S11 p100 → S12 p101 |
| Dropbox, S11 p102 | 10.6.79.218 | 10.62.20.229 | S11 p102 → S12 p102 |
| Dropbox-2, S12 p106 | 10.5.178.51 | 10.47.124.40 | S12 p106 → S13 p102 |

Each source has one learned local IP. Each S11 source has one non-self TCP
destination in truth3; **no Dropbox-2 pair is logged in truth3**. Its peer host
attachment is learned, but the association requires the older capture. These
inventories are not proof that every possible secondary flow was observed.
Run2 routes corroborate the direct S11→S12 and S12→S13 paths; truth3 does not
export ROUTES.

| Nominal window | S11 p100 attempts / repeats | S11 p102 attempts / repeats | Dropbox-2 attempts / repeats |
|---|---:|---:|---:|
| 0–4 s | 525 / 50 | 657 / 65 | 210 / 14 |
| 4–8 s | 525 / 48 | 657 / 66 | 0 / 0 |
| 8–12 s | 0 / 0 | 0 / 0 | 210 / 46 |
| 12–16 s | 525 / 57 | 657 / 58 | 210 / 75 |
| 16–20 s | 525 / 53 | 657 / 64 | 0 / 0 |
| 20–24 s | 0 / 0 | 0 / 0 | 210 / 181 |
| 24–28 s | 525 / 47 | 657 / 53 | 210 / 85 |
| 28–32 s | 525 / 63 | 657 / 68 | 0 / 0 |
| 32–36 s | 0 / 0 | 0 / 0 | 210 / 15 |

Data attempts are cumulative source byte differences / 1,000. The source ACK
ingress counters are zero; the sole startup announcement is zero bytes.
The initial snapshot is at time zero; subsequent cutoffs are nominal time plus
2,001,984 ns. Byte and repeat snapshot timestamps match exactly at every used
cutoff. The four-second counts are therefore not held-value estimates.

"Repeat" means nonzero sequence equal to or below the prior highest value in
the logger's sequence state, aggregated to a port. Zero is skipped. Resets,
wraps, mixed streams and genuine retransmissions can all affect this statistic;
it is not a unique-sequence ledger. The relevant logger implementation matches
the uploaded source revision `bc1c79a` byte-for-byte (`run3_discovery.rs` SHA256
`80d92f998632526a163658603496e1b4408aa8794ec696695675ab86080e1b08`).

## The underlying rhythm is six seconds, not four or twelve

A two-second burst every six seconds falls into four-second bins as
`active, active, quiet`, repeating every twelve seconds. That is the alignment
of the six-second traffic period and the four-second measurement grid.
The four-second table does not mean either S11 host transmits for four seconds.

| Evidence | S11 Dropbox sources | Dropbox-2 | Limits |
|---|---|---|---|
| Truth1 | Named 10.6.79 source sends in second bins 0–1, 6–7, 12–13, 18–19, 24–25, 30–31, 36–37; 438 packets per complete pair of bins | Active at 2, 8–9, 14–15, 20–21, 26–27, 32–33, 38; 141 per complete pair | Other Dropbox prefix is not named in truth1's dictionary. S12 second 3 has no traffic record: unknown, not quiet |
| Truth2 | Both named sources active in the same bins 6–7, 12–13, 18–19, 24–25, 30–31, 36–37; 438 and 547 packets per pair | Active in 2–3, 8–9, 14–15, 20–21, 26–27, 32–33, 38; 175 per complete pair | S11 second 0 missing. Sparse per-second cells can be held; preserve explicit updates separately |
| Truth3 | Repeats increase during nominal 0–2, 6–8, 12–14, 18–20, 24–26, 30–32, 36–38 s, for both ports | Repeats increase during 2–4, 8–10, 14–16, 20–22, 26–28, and part of 32–34 / 38–40 s | No fine emission histories for these ports; no repeat increase alone does not prove silence |

Truth2's non-startup active data cells in this table are explicitly transmitted
updates. Its explicit zero updates also support the quiet transitions. The
reconstructed files retain which values were held. Numbered TCP class 1 and
unnumbered/sequence-zero TCP class 129 are disjoint and must be summed.
They are not two copies of the same count.

The absolute rate changes across runs: the named larger Dropbox gives roughly
438 → 547 → 657 attempts per burst, and Dropbox-2 gives 141 → 175 → 210.
That is approximately 1 : 1.25 : 1.5 scaling, allowing for quantization and the
older measurement limitations. Do not make 525 or 657 literal detector rules.

The evidence supports a fixed phase relationship. It does not show that the
hosts coordinate with each other or that Dropbox-2 waits for their completion.
Separate configured start times explain the same alignment. At one-second
resolution, the older series supports an approximately two-second offset;
millisecond synchronization is unmeasured.

## The repeats have a particularly strong ordinary explanation

At the common ~36.002 s endpoint cutoff:

| Counter | S11 p100 | S11 p102 | Dropbox-2 |
|---|---:|---:|---:|
| Source data attempts | 3,150 | 3,942 | 1,260 |
| Data offered to peer host | 2,999 | 3,740 | 1,066 |
| Forward difference | 151 (4.79%) | 202 (5.12%) | 194 (15.40%) |
| Peer ACKs emitted | 2,999 | 3,740 | 1,066 |
| ACKs back at source | 2,832 | 3,568 | 1,066 |
| Return ACK difference | 167 (5.57%) | 172 (4.60%) | 0 |
| Sequence repeat observations | **318 (10.10%)** | **374 (9.49%)** | 416 (33.02%) |
| Forward + return differences | **318** | **374** | 194 |

For **both S11 senders**, repeat count equals the sum of the forward and return
shortfalls exactly. Equivalently, attempts minus repeats equals returned ACKs.
The cutoff is in their quiet phase, reducing in-flight ambiguity. This is a
strong aggregate consistency check for normal retries, although it cannot
associate a particular repeated sequence with a particular lost packet.

If each direction loses about 5%, a successful data-plus-ACK round trip has
probability `0.95 × 0.95 = 0.9025`. About **9.75%** of attempts therefore fail
to produce a returning ACK. Both observed repeat fractions closely match that
simple model. Independence and a constant loss probability are assumptions in
this calculation, not facts recovered from the aggregate log.

S11 reports zero queue refusals over all recorded seconds 0–38. That does not
contradict wire loss: the public simulator applies wire loss after serialization,
outside the queue-refusal counter. This is consistent with already-won
[Egg 16, the leaky link](../../claim-wireloss/RESULT.txt), not evidence of a
second loss mechanism just because the source counters remain steady.

Dropbox-2 is a separate case: its path uses the already-won breathing link.
Its repeats do **not** equal its endpoint shortfall. Delayed ACKs and timeout
retries can resend data that eventually reaches the peer. The 86.19% repeat
window is real, but it must not be reported as 86% packet loss. Only 29 of that
window's 210 attempts are not classified equal/below-highest; that does not
prove 29 distinct new packets. The first-hop refusal counter is shared with
Backup and other traffic, so it cannot attribute drops to Dropbox-2 alone.

## A public-engine control reproduces the counts exactly

[`mechanism.rs`](mechanism.rs) directly imports this checkout's public
`src/flow.rs`. It uses two seconds on, four off; start offsets 0, 0, and 2 s;
1,000-byte packets; and fixed active rates 2.1, 2.625, and 0.84 Mbit/s.
These parameters are a reconstruction chosen to explain the observations,
not recovered hidden-world configuration. Successful ACKs take 4 ms; data and
ACK attempts independently lose 0%, 5%, or 20% under a deterministic RNG.

| One-way loss in the control | p100 total attempts / retries | p102 total attempts / retries | Dropbox-2 total attempts / retries |
|---|---:|---:|---:|
| 0% | 3,150 / 0 | 3,942 / 0 | 1,260 / 0 |
| 5% | 3,150 / 300 | 3,942 / 378 | 1,260 / 127 |
| 20% | 3,150 / 1,132 | 3,942 / 1,418 | 1,260 / 474 |

All **81 window-count comparisons** match truth3 exactly: three sources × three
loss settings × nine windows. The uniform-loss control is not intended to
reproduce Dropbox-2's breathing-link retry fractions.

The reason is visible in `FlowEngine::tick`: at each pacing opportunity, it
chooses a queued retransmission first, otherwise a new sequence. A retry uses
the same rate budget. With fixed demand and a fixed law, increasing losses
reduces fresh work rather than increasing total attempts. During an off period,
it can detect timeouts but waits until demand resumes before sending retries.

The control establishes that ordinary public-engine behavior is sufficient.
It does not identify the hidden sender's exact law. In particular,
`rate_at = min(demand, law_rate)` means a demand-limited adaptive flow can also
hold its observed rate while its internal ceiling changes. Four-second totals
cannot exclude within-burst adjustment.

## What this means for another egg

The synchronized pauses, exact totals and ~10% repeats are a weak standalone
new-egg lead: periodic demand plus the known leaky link explains all three.
A detector for just that combination would also match an ordinary sender in
the public-engine control. Neither a local reconstruction nor this audit
establishes a hidden YES/OFF classification.

To distinguish an additional sender anomaly, measure **per-flow source attempts,
new/repeated sequences and returning ACKs in 100 ms bins** through several
complete six-second cycles, with unambiguous sequence state and explicit
coverage. Compare recovery and fresh-work rate against ordinary on/off senders
under the same known loss. An unexpected mid-burst pause, extra stream, or
response that the ordinary engine cannot explain would be more discriminating
than the exact burst quota or shared start phase.

## Reproduction and coverage

All raw logs decode completely: truth1 **64,509 B**, truth2 **50,490 B**, truth3
**47,295 B / 2,189 records**. Complete decoding is not complete observation.
Input/decoder hashes and identity details are in [`summary.json`](summary.json).
The uploaded logger's repeat code was also checked against its source commit.

```sh
python3 runs/submit/run3/dropbox-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
rustc --edition=2021 -Awarnings runs/submit/run3/dropbox-analysis/mechanism.rs -o /tmp/dropbox-mechanism
/tmp/dropbox-mechanism > runs/submit/run3/dropbox-analysis/mechanism.csv
```

Evidence: [`windows.csv`](windows.csv), [`repeat-intervals.csv`](repeat-intervals.csv),
[`older-explicit.csv`](older-explicit.csv), [`older-traffic.csv`](older-traffic.csv),
[`older-pairs.csv`](older-pairs.csv), [`mechanism-summary.json`](mechanism-summary.json).
No detector was built and no claim was submitted for this investigation.
