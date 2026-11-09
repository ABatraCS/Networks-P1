# Run3 collector address dictionary — ID-only format

Network reports retain full-IP tags 50/51. New log records use only exact-IP
IDs: no endpoint mode byte, customer-prefix/host suffix, or literal fallback.
The collector holds **2,048 IDs (0–2047)**, independently of each switch's
350 native IP counters. IDs are assigned in first-written order (source before
destination in pairs), never reused or evicted. IP zero and ID zero are valid.

| Item | Encoding | Bytes |
|---|---|---:|
| New address definition | IPv4:u32le; ID implied by dictionary order | 4, once per IP |
| Definition-frame header | tag57:u8, definition_count:u16le | 3 when definitions are needed |
| Pair | class:2 bits, source ID:11 bits, destination ID:11 bits | 3 |
| Other IP field | ID:u16le (must reference 0–2047) | 2 |

A write introducing addresses has this layout:

```
57 | definition_count:u16le | IP:u32le* | tag55/56 record
```

The definitions and their first referencing record share **one atomic LogWrite**.
The count must be nonzero; IDs are implicitly contiguous from the next available ID,
unique by IP, and used in first-occurrence order by the following record. A write
with no new addresses begins directly with tag55/56. There is no recurring
per-record dictionary header. A failed/skipped write commits no definitions.
The decoder commits only a complete valid frame; truncation, undefined IDs,
redefinitions and unused/reordered definitions are errors, never guessed IPs.

**Tag 55** keeps the tag51 subtype/switch/tick/offset/row-count header. Supported
subtypes: 0 pairs, 1 destination totals, 6 candidates, 7 selection, 10 source-port
mapping and 14 camera pins. Pair words are serialized as three little-endian bytes:

```
word = class | (source_id << 2) | (destination_id << 13)
bits 0–1: class; bits 2–12: source ID; bits 13–23: destination ID
```

Every pair costs 3 bytes regardless of ID range. Other supported IP fields use
one u16 ID; absent camera pins have no ID. All non-IP fields remain unchanged.

**Tag 56** replaces the full IP with a u16 ID for camera subtypes 4/5 (main
window) **and 6 (early reference)**. Start, flags, masks and codes stay unchanged.
For known IDs the main two-sided window is 234 B and the 50-bin reference is
124 B; first-use definitions add 7 B for one new IP. Network sizes remain
236 B and 126 B respectively.

**Dictionary exhaustion:** a record that needs an ID beyond 2047 is rejected
atomically. Existing IDs remain usable. The collector attempts one explicit
**tag51/subtype19**, row_count=1, `limit:ULEB64` marker; if log space prevents it,
that attempt can retry. Rejected summary records remain pending and pair/fine
omission accounting remains in force. No whole-record full-IP fallback is used.
A marker is not counted as a successful write of the rejected data record.

Definitions and frame bytes count against the originating record's actual log
budget, including the 4,096 B pair allowance and its 512 B late-UDP reservation.
First sightings can cost more than the previous codec; repeated pair rows are
always 3 B. This is a format simplification, not a promise that every workload
becomes smaller or that all possible addresses fit.

The previous **tag54** frame remains read-only compatible with its original
`count:u16le | (ID:u16le, IP:u32le)*` payload. Explicit IDs must still be contiguous.
Tag57 saves exactly **2 B per newly defined IP** versus tag54 (up to 4,096 B
for 2,048 definitions), without removing observations or changing row widths.
Frame counts delimit the definitions; the following record tag identifies its
layout. Both remain necessary for atomic validation.

Historical tags **52/53** remain **read-only compatible** with their original
512-entry mode-based dictionary. New encoders never emit those tags. Their
old mode1 u16 encoding is not silently reinterpreted. Decoding restores canonical
full-IP records for existing analysis tools. Read complete ordered logs with
preceding dictionary context, not isolated writes.
