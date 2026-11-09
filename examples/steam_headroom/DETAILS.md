# Steam measurement details

The [README](README.md) contains the complete behavioral rule. Thresholds are
chosen for this hypothesis, not published grader requirements.

## What gets counted

S7 counts TCP Data entering from a host; S12 counts the same IP pair's TCP Data
offered to a host. Both count total ingress and offered-egress bytes on the two
host ports and the S7-S12 ports. Keepalives and logger reports are excluded.
Capacities are initial advertised values. Offered egress is before queue
admission, not confirmed transmission or delivery; small wire losses or
subsecond congestion can escape these checks.

The peak is the maximum of the smaller endpoint rate in each shared two-second
window with no recorded port drops. It must reach 90% of the minimum advertised
path capacity. The average uses source bytes divided by elapsed time across all
eligible intervals: source rate >0, all measured port directions ≤70% loaded,
and no recorded port drops. Require at least eight such intervals and average
≤50% of peak. High-rate intervals can contribute if they meet those conditions.

The local profile filter uses the same 90% constant against each switch's
minimum host/link capacity. It can be more restrictive if endpoint capacities
differ. The truth path's observed capacities are all 10 Mbit/s.

## Valid measurements

- Fixed scope: S7 and S12; their connecting port is learned from keepalives.
- One immutable TCP source/destination pair and path per host slot. A mixed
  pair or route change disqualifies that slot. Host ports 100–163 are supported.
- 36 cumulative snapshots near seconds 1–36 give 35 intervals. Missing samples,
  counter decreases, overflows, or callbacks more than 20 ms late invalidate
  the capture. Matching endpoint cutoffs must differ by at most 10 ms.
- At most four selected profiles per switch. Overflow produces an invalid
  marker. Missing profile halves cannot form a match; conflicting duplicates,
  malformed records and invalid markers reject. Identical duplicates are allowed.

## Log budget

At 36 s, S12 writes locally and S7 sends one 600-byte chunk per 100 ms directly
to S12, then repeats its chunks once. Normal draining ends around 37.5 s.
Starved reports can cause a false negative.

| Resource | Maximum |
|---|---:|
| One profile | 2 × 600 = 1,200 B |
| One source pair | 2,400 B |
| Eight profiles | **9,600 B log** |
| Invalid frame | 600 B |
| S7 exports, including repetition and packet headers | 9,920 B |
| Tested serialized report callback | 625 / 4,096 B |
| Modeled timer input: 64 host + 4 network ports, two drop queues | 3,956 / 4,096 B |

Frame: `SHC1 | side:u8 | host_slot:u8 | half:u8 | invalid:u8 | payload:592 B`.
Profile: source/destination u32, host/link ports u16, host/link capacities u64,
four reserved zero bytes, then 36 rows of eight u32 values. All integers are LE.
Rows contain cutoff ms, candidate bytes, host ingress/egress bytes, link
ingress/egress bytes, and cumulative host/link drop counts.

## Evidence and tests

Run3 can be re-analyzed from the repository root:

```sh
python3 scripts/analyze-steam-truth.py --decoder-root /path/to/run3-decoder
python3 scripts/analyze-steam-load.py --decoder-root /path/to/run3-decoder
```

This fully decodes 47,295 bytes. Its four-second host counters include all
packet classes; they do not provide the complete one-second path-load history
required by the claim. Host mappings are best effort, not proof of exclusive
IP-pair ownership. No end-to-end pass on a compatible truth log is asserted.

The load analysis fully decodes truth runs 1, 2 and 3. Runs 1/2 have direct
S7–S12 arrival counters. For run3 it inventories all 19 host ports at S7/S12,
uses run2's routes to select Steam and both Amazon shopper groups, and sums
their ingress bytes in each direction. Both endpoint sums are retained for
comparison. This supports spare capacity in the seven low four-second windows,
conditional on the same routing; it does not replace one-second port counters.
See the [load evidence](../../runs/submit/run3/steam-load-analysis/FINDINGS.md)
for numbers, source hashes, coverage and reconstruction limits.

Local controls run at loads 1.0 and 1.5. The original 6 Mbit/s peak worlds fall
below the 90% selection threshold at load 1 and reach it at load 1.5. Their
traffic remains unchanged. New controls exercise tiny active rates and rates
above the removed 25% band. Pure on/off and steady traffic remain negatives.

Raw-trace audits compare candidate, host and link ingress counts, allowing
less than 1 ms for stored timestamp precision. They do not independently audit
offered-egress or drop counters. Tests are same-author hypothesis models.
Historical packages and the initial test-generator corrections remain in their
original validation directories; they have not been overwritten.
