# Run 3: refusal, loss and sequence-repeat audit

**Later server result:** claim 25 (Nov 8, 2026, 11:24pm) awarded **Egg 9 · Traffic · The microburst** to the relaxed camera-drops pair (+8, medium). See [claim archive](../../claim-camera-drops/README.md). The investigation below predates that result; it does not prove a shallow queue caused the microbursts.

Audited November 8, 2026. Scope: all recorded egress refusals, every nonzero
sequence-repeat port, and the final endpoint counters. No new simulation or
claim. Decoder/source checkout: 5670e37. `summary.json` records raw-log and
decoder hashes, coverage, per-second refusals, and all named endpoint counters.

## Direct refusal inventory

All 47,295 log bytes decode, yielding 2,189 records. There are 581 DROPS records.
Every switch covers seconds 0–38 except S5, missing 30–33. Missing is not zero.
Both nonzero-drop switches have complete coverage. No report-queue drops appear.

| Direction | Non-report refusals, seconds 0–38 | Nonzero seconds | Classification |
|---|---:|---:|---|
| S6 p2 -> S7 | 5,150 | 39 | Repeated burst congestion affecting both cameras; shallow queue is a supported hypothesis, not a confirmed egg |
| S12 p2 -> S13 | 2,323 | 25 | Queue congestion on the already-won breathing link, Egg 15; affects Backup and Dropbox-2 |

No other switch or host port reports nonzero refusals within this coverage.
These are port-wide queue-admission refusal counters, not per-customer loss
counters. The printer calls the non-report category "customer"; it is calculated
by subtracting report-queue refusals, so do not assume every count is app data.
The format does not preserve pool-full versus queue-full versus policy reasons.
Wire loss, TTL expiration and other failure mechanisms are not ruled out by zero
queue-refusal counts. Public simulator wire loss happens after transmission and
does not increment this counter (`src/sim.rs`, `handle_serialization_done`).

## Endpoint cross-check at approximately 36.002 seconds

Numbers below exclude the single zero-byte startup announcement. For these
single-stream data endpoints, packet/byte counts and separate ACK counters
support the decomposition. Received means offered to the receiver host at its
switch; peer-generated ACKs provide an additional check. These are attempts,
including retransmissions, not unique sequence counts. Small deficits may be
packets in flight at the cutoff.

| Source | Data emitted | Data offered at peer | Difference | Peer ACKs emitted | ACKs back at source |
|---|---:|---:|---:|---:|---:|
| Cam-A, S6 p103 -> S7 p105 | 6,232 | 3,876 | 2,356 (37.8%) | 3,876 | 3,876 |
| Cam-B, S6 p101 -> S7 p106 | 6,232 | 3,876 | 2,356 (37.8%) | 3,876 | 3,876 |
| Backup, S12 p103 -> S13 p101 | 29,459 | 27,684 | 1,775 (6.0%) | 27,683 | 27,682 |
| Dropbox-2, S12 p106 -> S13 p102 | 1,260 | 1,066 | 194 (15.4%) | 1,066 | 1,066 |
| Dropbox, S11 p100 -> S12 p101 | 3,150 | 2,999 | 151 (4.8%) | 2,999 | 2,832 |
| Dropbox, S11 p102 -> S12 p102 | 3,942 | 3,740 | 202 (5.1%) | 3,740 | 3,568 |
| Ledger, S9 p100 -> S13 p100 | 5,017 | 5,015 | 2 (0.04%) | 5,015 | 5,015 |

S6->S7 refusals before second 36 total 4,750, compared with a combined camera
shortfall of 4,712. S12->S13 refusals over that interval total 2,019, compared
with a combined Backup/Dropbox-2 shortfall of 1,969. Do not assign the residual
38 or 50 packets without a packet trace: counters differ in scope and cutoff.

Dropbox's return ACK shortfalls are 167 and 172, approximately 5.6% and 4.6%
of peer ACKs. Forward and reverse deficits with zero queue refusals fit the
already-won S11<->S12 leaky link, Egg 16.

## Every nonzero sequence port, at the same cutoff

| Source/port | Equal highest | Below highest | Classification |
|---|---:|---:|---|
| Cam-A S6 p103 | 0 | 3,922 | Retransmission-compatible; strong independent congestion/loss evidence above |
| Cam-B S6 p101 | 0 | 2,809 | Same; different repeat counts do not establish different loss rates |
| Home users S2 p106 | 1 | 3,711 | Shared highest-sequence register mixes TCP and planted UDP; not evidence of loss |
| Vault S3 p102 | 2,835 | 0 | Echo, already-won Egg 8; near-50% repeated-sequence fraction |
| Backup S12 p103 | 0 | 2,271 | Retransmission-compatible on breathing link |
| Ledger S9 p100 | 229 | 1,595 | Delay/reordering/retry explanation; almost no outstanding endpoint deficit |
| Dropbox-2 S12 p106 | 102 | 314 | Retransmission-compatible on breathing link |
| Dropbox S11 p102 | 1 | 373 | Retransmission-compatible on leaky link |
| Dropbox S11 p100 | 0 | 318 | Retransmission-compatible on leaky link |
| Netflix S3 p101 | 0 | 270 | Side-channel sequence stream sharing a port; not demonstrated loss |

Home users: all 48,714 data packets (3,622,664 bytes) are offered at Fastly,
and all 3,713 peer ACKs return. Below-highest jumps from 4 at 15 s to 1,649
at 16 s when the flood starts. This supports cross-stream contamination of
the per-port maximum; it does not independently recover the planted sequence
values. The counter groups all nonzero-sequence Data, not TCP only.

Netflix: all 17,889 data packets (17,672,200 bytes) are offered at its peer.
The 270 below-highest observations fit the already-won side channel, Egg 1.
The ACK/data difference must not be called loss: the full data volume reaches
the receiver switch. The byte/packet mix is consistent with 271 200-byte side
packets plus 17,618 1,000-byte main packets, with 17,617 ACKs by the cutoff.

Ledger's run2 data routes split S9->S8->S13 and S9->S14->S13. The latter crosses
the slow 13–14 link targeted by the winning Egg 10 (The shuffle) claim. That
supports a retry/reordering explanation, not another demonstrated dropping
link. Individual timeout/fast-retransmission causes cannot be recovered from
these aggregate counters. Run3 lacks ROUTES: full paths are carried from run2,
while run3 directly verifies the endpoint attachments and recurring delays.

## Implication and limits

The camera bottleneck remains the substantial loss behavior without a confirmed
egg attribution. Both cameras are affected equally in run3. Queue refusals are
real; a deliberately shallow queue and its hidden-egg identity remain hypotheses.
The known breathing and leaky links explain the other substantial measured
shortfalls. None of the remaining nonzero sequence counters alone demands a
new loss mechanism. This is not proof that no unobserved loss exists.

Small one/two-packet differences at other endpoints are cutoff/in-flight
candidates, not classified losses. UDP does not require ACKs. Run3 cannot
provide a complete per-packet loss ledger, and absent S5 reports are unknown.

Reproduce from the main checkout with a compatible decoder checkout:

```sh
python3 runs/submit/run3/drop-analysis/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37 > runs/submit/run3/drop-analysis/summary.json
```

References: `../readable.txt` lines 3214–3265 (endpoints), 4559–4577 (latency),
6350–6418 (refusals); `../../run2/readable.txt` routes beginning at line 8698;
`../../claim-wireloss/RESULT.txt`, `../../claim-egg28/RESULT.txt`.
