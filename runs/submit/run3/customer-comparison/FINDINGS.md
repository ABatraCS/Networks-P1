# Customer comparisons: behavior versus shared names

Audited November 8, 2026. Compared all **53 host attachments / 954 four-second
windows** in truth 3, the separate ACK counters, observed source/peer identities,
and the available truth 1/2 customer counters. All three original logs decode
fully: 64,509 / 50,490 / 47,295 bytes. This is an aggregate survey, not a claim
that every host has fine-grained or complete per-flow observation.

**The six repeated source labels are Dropbox, Sync, Zoom, Login, Fortnite,
and Amazon (shoppers).** Their relationships differ. Dropbox and Sync are
separate senders with distinct peers; Zoom and the ordinary Fortnite entries
are opposite endpoints. Login is two communicating populations, including
three learned S7 source IPs and one S8 host. The label is not a unique identity.

## All repeated labels, plus the related special cases

| Group | Direct comparison | Is there a behavioral difference? | Interpretation |
|---|---|---|---|
| **Dropbox ×2** | S11 p100/p102: aligned roughly 2 s on / 4 s off; 525 vs 657 attempts per active truth-3 window. Forward shortfalls 4.79% vs 5.12%; repeat observations 10.10% vs 9.49%. | **Primarily rate, not a different response pattern.** | Both fit fixed attempt budgets with retries on the already-won S11–S12 leaky link. No distinctive extra behavior demonstrated by comparing them. |
| **Dropbox-2 versus those two** | S12→S13, bursts about 2 s later and 210 attempts per active 4 s window; 15.40% endpoint shortfall and 33.02% repeat observations overall. | **Yes: phase, rate and network symptoms differ.** | Different path: the already-won breathing link. Delay can explain retries exceeding the endpoint shortfall. An additional customer egg is unresolved, not excluded. |
| **Sync ×2** | S1 p101/p102: exact same nonzero 100 ms bins over [18,28) s; complete bursts start 19.9/23.9 s, span 11 bins and contain 64 vs 70 packets. | **Rate differs; measured timing does not.** | Both start late and repeat every 4 s. No one-sided stall, pause, catch-up or loss asymmetry is demonstrated. C23's individual late-start claim failed; that does not test every possible paired behavior. |
| **Zoom ×2** | S0 p100 and S10 p100 exchange UDP. Both emit exactly 675 200-byte data packets in each post-startup 4 s window. At 36 s, both source and peer-offer counters contain 1,215,200 B. | **No observed volume/timing difference at 4 s resolution.** | These are opposite endpoints, not two copies of a log entry or two unrelated senders. No fine packet-spacing comparison is available. |
| **Login ×2** | S7 p108 keeps sending; S8 p101 stops originating application data at 18 s but continues returning ACKs. | **Yes, a major functional difference.** | Already won **Egg 17, The hung server**. Raw packet counts obscure this because ACKs continue after data stops. |
| **Fortnite ×2, ordinary endpoints** | S2 p104 and S4 p101 exchange UDP: approximately 328.125 vs 346.875 packets/s in regular truth-3 windows, all 200 B. | **Rate differs; both ordinary sources remain steady at measured resolution.** | Distinguish them from the special player on S2 p103. S4's received total also includes that player's traffic and is not a pure comparison with S2 p104 alone. |
| **Fortnite player versus ordinary Fortnite** | S2 p103 pauses for 11 recorded 100 ms bins, then emits 73–78 packets in two bins and resumes ordinary 5–6 packets/bin. | **Yes: pause followed by conserved-volume catch-up.** | Already won **Egg 13, Fortnite cheater**. Unlike a simple lower rate, this changes when traffic is emitted. |
| **Amazon shoppers ×2** | S7 p104/p109: approximately 8 s on / 8 s off, with the second group about 4 s later; active rates roughly 191.25 vs 144.25 packets/s in truth 3. | **Rate and phase differ; both groups are intermittent.** | Two source populations with distinct peers. Their aggregate difference does not itself establish an egg. |
| **Prime versus its parent shopper group** | S7 p100 is continuously active at roughly 56.25 packets/s, 200 B each, while the same-/24 shoppers are intermittent and use 1,000 B packets. | **Yes: continuous individual versus intermittent population.** | This is the contrast used by the already-won **Egg 12, Amazon shopping bot**. The /32 must take precedence over its enclosing /24 when assigning names. |
| **Netflix versus Netflix live** | Both at S3, distinct host ports. Ordinary Netflix is continuously active with a smaller side component. Live has 2 s on / 2 s off in the older one-second series. | **Yes: emission schedule and packet mix differ.** | Netflix's side channel is already **Egg 1**. Netflix live remains the user-confirmed customer lead owned by Arnav; this comparison does not identify its exact hidden rule. |
| **Cam-A versus Cam-B** | Both emit 6,232 attempts through ~36 s in truth 3 and both peers see 3,876. Their 100 ms histories align in the recorded interval, but repeat observations differ (3,922 vs 2,809). | **Equal truth-3 sending/delivery totals, different sequence histories; older runs had unequal delivery.** | The camera-drops pair already won **Egg 9, The microburst**. Repeat differences do not imply unequal loss. Alignment was retired without submission. |

The observed source identities and IP pairs are exported in `observed-pairs.csv`
and `run3-endpoints.csv`. Pair inventories are incomplete. In particular, run3
logs the Zoom direction S10→S0, while run2 logs S0→S10; their endpoint counters
support two-way traffic. This is supporting cross-run evidence, not two direct
run3 pair records. Sync's peer association also comes from the older pair logs.

## The differences that could otherwise be misread

### Dropbox: scale the counts before comparing

Through ~36 s, the two S11 sources send 3,150 and 3,942 attempts; their peers
see 2,999 and 3,740 and the sources see 2,832 and 3,568 ACKs. Thus:

- p100: 151 forward shortfall + 167 return shortfall = **318 repeats**.
- p102: 202 forward shortfall + 172 return shortfall = **374 repeats**.

The exact aggregate equalities strongly support similar ordinary retry behavior.
They do not map each repeated sequence to a particular lost packet. Their rate
ratio is about 1.25; both on/off masks agree in all nine observed four-second
windows. Dropbox-2 is the important exception, but also changes the network path.
See [the focused comparison](../dropbox-analysis/FINDINGS.md) and
[Dropbox-2 timeout controls](../dropbox2-analysis/FINDINGS.md).

### Sync: same timing even at 100 ms resolution

Both ports have exactly the same 23 occupied bins in the 100-bin [18,28) s
capture: two complete 11-bin bursts and one final partial bin. During each
complete burst, p101 emits one boundary packet followed by 6–7 packets/bin;
p102 emits one boundary packet followed by 6–7 packets/bin, more often seven.
The complete per-port pattern repeats exactly four seconds later.

At ~36 s, source byte counts imply 257 and 281 data attempts, versus 256 and
280 returned ACKs. That one-packet difference in each is consistent with the
next burst just beginning at the snapshot boundary; it is not evidence for
one sender being lossy. Both dedicated source-ingress ACK counts are zero.
No nonzero repeat record was found for either Sync port. The fine capture
cannot prove their exact initial [0,18) or final [28,39) behavior; run2 provides
the broader late-start evidence.

### Login: ACKs can conceal a stopped application

In a normal post-20 s four-second window:

| Source port | Total source packets | Source bytes | Interpretation |
|---|---:|---:|---|
| S7 p108 | 150 | 15,000 | 150 × 100 B application packets |
| S8 p101 | 150 | 6,000 | 150 × 40 B ACKs; no new application data |

The same total packet count therefore hides opposite roles. Before the stop,
S8 commonly has 300 packets / 21,000 B per window: 150 data + 150 ACKs. The
16–20 s transition window has 225 packets / 13,500 B: 75 data + 150 ACKs.
These decompositions match the explicit run2 data cessation and final run3 ACK
counters. They must not be generalized to unknown packet-size mixtures.

### Four-second counters can hide different schedules

Netflix live emits 702 data packets in each regular four-second window, making
it look constant at that resolution. Run2's one-second profile instead has
roughly two active seconds followed by two quiet seconds. Sync has a similar
aliasing issue: 64/70 attempts every four seconds does not mean continuous
sending. Uniform totals are not enough to classify burstiness or coordination.

## Other named conversations checked in the same sweep

These are not duplicated sender labels, but their role differences matter when
comparing all host traffic. The numbers below are direct aggregate observations,
not extra egg classifications.

| Conversation / sender | Survey observation |
|---|---|
| **Home users ↔ Fastly** | Home ingress rises sharply during the middle of the run (e.g. 12,412–12,413 total packets per 4 s versus 412–413 beforehand). Fastly's outgoing packets combine responses and ACKs, so compare packet classes rather than totals. The earlier audit identifies a UDP component; this survey does not assign a new egg. |
| **Cloudflare users ↔ Cloudflare** | Ordinary steady windows show 2,100 source packets / 210,000 B versus 4,200 server packets / 2,184,000 B. The server-side mixture includes ACKs plus response data, not simply twice the request rate. |
| **Akamai users ↔ Akamai** | Steady 25 requests of 299 B per regular 4 s window; server traffic mixes ACKs and replies. A separate destination audit finds a roughly 70% hotspot, with attribution/learning limits. This is an unresolved distribution lead, not a difference between two same-named senders. See [Akamai analysis](../akamai-analysis/FINDINGS.md). |
| **Steam versus Backup** | Steam has repeating low/high attempt windows (375 versus 5,000 in truth 3) on S7→S12; Backup varies while competing on S12→S13. They are different paths. Steam's polite-downloader behavior and the breathing link are already won. |
| **Vault → peer** | Approximately 630 attempts per regular 4 s window, with 2,835 equal-highest observations by 36 s. The receiver ACKs copies, so ACK volume is not unique work. Already-won echo evidence. |
| **Ledger → peer** | Regular windows contain 557–558 attempts; 5,017 emitted versus 5,015 offered at peer by 36 s, despite 1,824 old-sequence observations. Repeat count alone is not loss; prior routing/delay evidence supplies alternatives. |
| **Offsite → peer** | Regular windows contain 1,455 attempts; 13,096 emitted versus 13,095 offered at peer by 36 s. No major endpoint deficit emerges from this survey. |
| **Jane Street → peer** | Regular windows alternate 412/413 200-byte attempts. Source bytes exactly match peer-offer bytes at 36 s; the peer sends no positive-byte traffic in these counters. |
| **Ping and peer** | Both send approximately 117–118 packets per 4 s, 64 B each; no ACK-class packets. Bidirectional source totals agree; one-packet cutoff differences are not established loss. |
| **Mapper** | Approximately 117–118 64-byte attempts per 4 s, but the already-won traceroute behavior depends on TTL/routing rather than a distinctive volume curve. Its ultimate target is not independently mapped as a named source in this capture. |

One host attachment, S7 p111, has only its zero-byte announcement and no learned
name; it remains **unknown**. Nothing in this survey assigns it a customer or
interprets its silence as an egg.

## Conclusion and coverage

For the original question, neither the two S11 Dropboxes nor the two Syncs
shows a clear qualitative split in the measured behavior. The pair differences
are mostly rate, while paired starts remain aligned. The strongest qualitative
splits among the other families are **already-won** Login, Fortnite and Amazon
behaviors. Netflix live remains distinct and unresolved; Arnav owns that lead.
Shared timing may be configured independently and is not proof of communication
between the senders. This audit does not prove that any unclaimed family lacks
an egg.

No detector, claim, or existing source files were changed. The audit outputs
retain raw port bytes/packets, separate final ACK counts, sequence counter
cutoffs, and older explicit-update flags. Source sizes/roles used in prose are
supported by byte/packet arithmetic and earlier protocol observations, not
assumed for every host. Old logs can omit customer identity or individual
seconds; absence is not universally zero. Equal four-second totals cannot
exclude different subsecond schedules.

Reproduce:

```sh
python3 runs/submit/run3/customer-comparison/audit.py --decoder-root /tmp/networks-fortnite-review-5670e37
```

Evidence outputs: `run3-endpoints.csv`, `run3-host-windows.csv`,
`observed-pairs.csv`, `older-traffic.csv`, `sync-fine.csv`, `summary.json`.
Input and decoder SHA256 values are in `summary.json`.
