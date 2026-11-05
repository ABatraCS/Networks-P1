# Netflix smaller unacknowledged TCP component (v2)

Build and validate everything: `make check-netflix-side`.
Submitted pair: `runs/submit/claim-netflix-side/`. **Claim 14 won Egg 1 ·
Customer · Netflix side channel**, confirmed by the Nov 5, 2026, 3:04pm Canvas
reply. Score increased from 88 to 92: easy, 4 points. Claims used: 14/30.

## Accepted destination rule (2026-11-05)

Decision: retain **fewer than 10 destination mismatches across the 38-second
measurement window: 0–9 allowed, 10 rejected**. There is no separate
per-second zero-mismatch requirement. Same-peer delivery is a well-supported
inference from both truth runs; 10 is a chosen tolerance, not a measured
boundary or a published hidden-grader rule.

Rechecking the original records strengthened the evidence:

- Both runs record only one non-self destination from Netflix:
  `10.17.72.115 -> 10.27.61.185`.
- Run1 records the same Netflix-attributed TCP totals entering at S3 and
  offered to host egress at S8: 12,920 packets / 12,763,200 bytes.
- Run2's specific peer independently shows the small component. Excluding
  startup, it receives 15,732 TCP packets / 15,541,600 bytes and generates
  15,494 ACKs. Assigning 1,000 bytes per acknowledged main packet leaves
  238 packets / 47,600 bytes: **200 bytes average**. These are held estimates,
  and the calculation assumes 1,000-byte acknowledged main packets.

This is stronger evidence than traffic merely sharing the S3–S8 link. It
still does not establish individual small-packet destinations: new-pair
records can miss connections, and the old logs lack per-pair size counters.
Another source sending small traffic to the same peer is a possible confounder,
but neither run records such a source in the pair records.

The self-addressed pair is the app's one zero-byte startup announcement,
recorded at second 0 as one "other" packet and a self pair. It terminates at
the local switch. It is not an ongoing TCP stream, and the current TCP/ACK
instrumentation excludes it from size groups and destination mismatches.

The earlier warning calling destination agreement unsupported was too
categorical and is superseded by this decision. Keep the existing restriction;
do not remove it or turn alternate-destination streams into positive controls
for this claim. The prepared pair and Downloads pair already implement the
accepted rule. That decision changed no code or WASM files. Claim 14 subsequently won egg 1
with this destination restriction retained.

## Rule

At S3, require the same attached sender to sustain a dominant bulk TCP stream
and a smaller TCP component to its ordinary peer. Require BOTH:

- Returning ACKs approximately match the dominant component, leaving a positive
  total packet/ACK shortfall consistent with the smaller component.
- The measured smaller component's total bytes / packets is strictly below
  500 bytes. Exactly 500 rejects. This is an average, not a per-packet cap.

There is no exact 200- or 1000-byte equality. The logger learns the largest TCP
data-packet size observed per local host port. Packets equal to or larger than
that learned size update the dominant group; smaller packets enter the smaller
group. A frequent bulk size is established by the persistence/rate predicates.
This is a conservative classifier for the observed fixed-size main stream,
not a general clustering algorithm for arbitrary variable-size TCP traffic.
A rare larger packet can invalidate subsequent classification; changing main
sizes can cause rejection. Startup is excluded from the decision.

Thus 199, 200, 201 and 499-byte components pass the size test. A mixture of
200 and 600-byte packets can pass at a 400-byte mean. A mixture averaging
500 bytes fails. Main sizes of 800 or 900 bytes also work.

## Exact measurements and format

Only S3 logs, locally. Every data packet is counted, not sampled. Each host
port 100..131 has six cumulative counters, emitted as one-second deltas:

1. Dominant TCP packet count.
2. Smaller TCP packet count.
3. Returning ACK count to that host port (harness-selected egress).
4. Smaller packets whose destination differs from the latest dominant packet.
5. Smaller TCP bytes.
6. Dominant TCP bytes.

Source/destination addresses, app IDs, port index and sequence numbers are not
hardcoded. The destination test assumes the observed single ordinary peer;
it is not a general multi-destination join. ACK counts measure offered host
egress, not individual confirmed receptions. They support an aggregate
unacknowledged-component inference, not per-packet ACK matching. ACK loss
balanced by acknowledged smaller traffic can mimic the rule.

Records are 29 bytes: magic 0x4e, version 2, port index u8, end-second u16 LE,
six u32 LE counter deltas. Port 254 is a heartbeat; 255 invalidates capture.
Version 1 logs are rejected. Missing timers/counter arrays invalidate capture;
previously active quiet ports emit zeros. At most eight active ports are
emitted; overflow invalidates instead of merging identities. Maximum possible
log is 10,179 bytes. Six arrays of 32 counters keep controller input bounded.

## Remaining explicit thresholds

Require all 39 heartbeats and no invalid records. Ignore the startup second.
For the same port, at least 35 of 38 subsequent seconds must have >=100
bulk packets, >=2 smaller packets, smaller count <=10% of bulk, bulk mean >=750 bytes. The broad bulk-size guard distinguishes
the observed Netflix profile from Vault's 500-byte profile; it is not an exact
packet-size requirement. S3 and this classifier remain truth-derived choices.

Across those 38 seconds require >=76 smaller packets, <10 destination
mismatches, positive smaller bytes, smaller mean <500, positive total/ACK
shortfall, and |bulk packets - ACKs| <= max(5, smaller packets/5).
The tolerance allows timing/rounding; it does not establish literally zero
ACKs for every smaller packet. Fully acknowledged smaller traffic fails.
Three interrupted seconds may pass; four do not. Hidden grading boundaries
are unknown, and local controls are not replicas of the hidden tests.

## Original truth evidence

The comparison below uses the 38 seconds after startup. A dagger (†) means
we assume each ACK accounts for one 1,000-byte main packet. The remaining
packet count and average size are then calculated, not assumed. Run2 uses
held-counter estimates. These are evidence checks, not direct detector passes.

| Detector rule | Run1 | Run2 |
|---|---|---|
| Sender at S3 | S3 | S3 |
| 39 logged seconds; ignore first | 39 available (seconds 0–38) | 39 available (seconds 0–38) |
| Pattern in >=35/38 seconds | 38/38 consistent with rate criteria† | 38/38 consistent with rate criteria† |
| Main traffic >=100 packets/sec | 326–327 ACK-accounted† | 407–408 ACK-accounted† |
| Smaller component >=2 packets/sec | 5 remaining† | 5–7 remaining† |
| Smaller/main count <=10% | 1.53% overall† | 1.54% overall† |
| Main mean size >=750 B | 1,000 B assumed† | 1,000 B assumed† |
| Smaller packets total >=76 | 190 remaining† | 238 remaining† |
| Smaller mean strictly between 0 and 500 B | **200 B calculated average†** | **233.6 B calculated average†** |
| Total packets exceed ACKs | 190 excess packets | 238 excess packets |
| Independently counted main packets approximately match ACKs: absolute difference <=max(5, smaller count/5) | Not independently testable | Not independently testable |
| Fewer than 10 destination mismatches total (0–9 allowed) | Not measurable | Not measurable |
| Learn main size and directly count smaller packets | No exact histogram | Sparse size samples; insufficient |

The calculated remaining mean is:

```text
(TCP bytes - 1000 * ACKs) / (TCP packets - ACKs)
```

For run1, this is (12,435,000 - 1000 * 12,397) / (12,587 - 12,397)
= 38,000 / 190 = 200 B. For run2, it is
(15,540,600 - 1000 * 15,485) / (15,723 - 15,485)
= 55,600 / 238 = 233.6 B. Individual remaining packets need not have these
sizes. Main-stream ACK loss or different main sizes change this interpretation.

Defining the main count from ACKs makes their agreement automatic, so this
calculation cannot independently validate the ACK-match predicate. The new
logger counts the size groups independently, making that predicate an actual
test. The original logs also cannot establish destination-conditioned counts
or full compliance with the new rule.

A different calculation, used by `python3 scripts/check-netflix-truth.py`,
assumes a 1000/200-byte two-size mixture and solves for the two counts. It gives
190 smaller packets in run1 and 228 in run2, excluding startup. Do not confuse
that conditional mixture calculation with the ACK-residual calculation above:
the latter gives 238 remaining packets in run2 and calculates their mean.

The A3 handout and submission instructions, original findings, submitted-claim
ledger, and run2 findings/odds were reviewed. Normal practice FlowEngine sends
fixed-size data; side_flow adds an unacknowledged stream and defaults to the
normal peer. Sequence numbering is not a plant discriminator. No claim ledger
is changed without a real reply.

## Validation

`make check-netflix-side` runs native unit tests, generated grid simulations
at loads 1/1.25/1.5, original practice worlds mapped to the grid, independent
full packet-trace audits, and adversarial log tests through the actual WASM.
The audit is native-only and excluded from the claim binaries. Raw full traces
are temporary; generated worlds, team logs, simulator output and summary
reports are retained under `runs/netflix-side-validation/`.

Results are in RESULTS.txt, AUDIT.txt and MUTATIONS.txt. Size variations below
500 and mixed 200/600 are positive controls; 500, 501 and mixed 499/501 are
negative controls. Other controls cover absent/short/late streams, UDP, wrong
sender/switch/destination, shifted ports, seeds, multiple source hosts, ordinary
loss, pauses, echo, unrelated traffic and logger overflow. Fully acknowledged
mixed traffic is tested by unit/log fixtures; ordinary acknowledged small-only
TCP is also simulated. The original truth logs are not converted into fake
exact-counter logs.

Latest validation: 120/120 simulations, 10/10 unit tests, 17/17 WASM mutation
tests, and six exact packet-trace audits (468 port-seconds) pass. Largest
observed log: 9,048 / 24,576 bytes.

Destination allowance update: fewer than 10 mismatches across the 38-second
window, regardless of which seconds contain them. No separate zero-mismatch
per-second requirement remains. Boundary test accepts 9 and rejects 10.

## Server result: claim 14

The user-supplied Canvas screenshot confirms **Egg 1 · Customer · Netflix
side channel**. See `runs/submit/claim-netflix-side/RESULT.txt` for the reply
transcription. The Downloads pair was rechecked against the archived hashes;
the screenshot itself does not identify binaries by hash. Preserve the submitted
WASMs and original source snapshot. The server result establishes the win,
not the exact hidden configuration or that every chosen threshold was necessary.
