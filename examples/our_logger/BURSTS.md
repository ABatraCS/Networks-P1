# Burst summaries

Truth builds (`routes` + `links` + `ttl`) count source-customer packets/bytes at host
ingress and offered packets/bytes on outgoing switch ports 0–7. The source
lookup uses the actual IP source, including ACK senders. Transit traffic is
counted only in offered-link counters. Announcements to the same host port,
keepalives, and logger reports are excluded. Existing traffic attribution is
unchanged. Link drops use the existing per-port customer-packet drop counters;
report-queue drops are excluded, and drops are never attributed to a customer.

Each switch diffs exact cumulative dataplane counters at nominal 100 ms timer
boundaries. For each ten-second window it keeps totals, independent packet and
byte maxima with their earliest bin, and the count of active bins. It sends
only its five largest customer byte peaks and five largest link drop totals.
A steady high-rate customer can rank highly: the ranking measures peak volume,
not a peak/average ratio. Zero-byte customers and zero-drop links are omitted.

The logging switch selects the global top five of each kind **among reports
received by 39.8 seconds**, then writes each window once. Local top-five filtering
preserves global top-five membership; exact u64 scores travel with candidates,
so compression cannot change ranking. Ties use source switch then customer/port
ID. Source rows are keyed by (switch, customer); the harness normally attaches
a customer at one source switch. Unknown sources share customer zero locally.

Windows are [0,10), [10,20), [20,30), [30,39). The final partial window gives reports
time to reach the logger before the 40-second run ends, as with existing logger
summaries. Missing timer ticks mark sampling incomplete; their multi-bin deltas
are excluded rather than reported as 100 ms peaks, so totals in that window
are also incomplete. Empty candidate records establish a switch's coverage.
The final header counts contributing switches, not expected switches; network
loss or reports arriving after the deadline can change the ranking. Absence
from a top-five list is not evidence of zero traffic or zero drops.

## Binary format

All multibyte fields are little-endian. Tags 26/27 are network customer/link
candidates; 28/29 are final log customer/link summaries. Old tags still decode.

Header (7 bytes):

```
tag:u8 switch:u8 window:u8 bins:u8 flags:u8 sources:u8 rows:u8
```

`switch` is the reporting switch for candidates, 255 for final summaries.
`window` is 0–3; `bins` is 100, or 90 for the last window. Flag bit 0 marks
incomplete sampling; bit 1 marks a partial window. `sources` is 1 for candidates
and the distinct reporting-switch count for final summaries. At most five rows.

Customer log row (9 bytes):

```
switch:u8 customer:u8 total_packets:log8 total_bytes:log8
peak_packets:log8 peak_bytes:log8 packet_peak_bin:u8 byte_peak_bin:u8 active_bins:u8
```

Link log row (14 bytes):

```
switch:u8 port:u16 total_packets:log8 total_bytes:log8
peak_packets:log8 peak_bytes:log8 packet_peak_bin:u8 byte_peak_bin:u8 active_bins:u8
total_drops:log8 peak_drops:log8 drop_peak_bin:u8 drop_bins:u8
```

Candidate rows add `score:u64` (exact peak bytes or total drops). Candidates
use the existing `[origin:u32][sequence:u32][records…]` report envelope and
bundling/deduplication. No individual 100 ms bins are transmitted. No chunking
is needed: each candidate record is at most 117 bytes.

`log8`: 0 is exact zero; codes 1–254 have lower boundary
`ceil(2^((code-1)/8))`, upper boundary `lower(code+1)-1`; 255 means at least
`lower(255)`. Encoding selects the greatest lower boundary no larger than the
count. Some small-value buckets are empty and never emitted. Both packet and
byte counts use this fixed scale (eight steps per doubling). The printer shows
integer ranges; it never presents compressed counts as exact measurements.
Peak bins are exact 0–99, or 255 for no peak. Ties choose the earliest bin.

Maximum added log size: `4 × (7 + 5×9 + 7 + 5×14) = 516 bytes`.
That space is reserved ahead of other records. Smaller candidate sets produce
smaller logs. Network reporting is larger and scales with the number of
switches; it is not subject to the 516-byte final-summary bound.

The printer shows summaries, coverage and flags, plus customer byte-peak bins
matching link offered-byte/drop peaks. These are timing observations only;
they do not establish routing or identify whose packets were dropped.
