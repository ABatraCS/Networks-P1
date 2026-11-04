# Endpoint traffic format

Truth builds (`routes`) count sends by actual source IP at host ingress, and
receives by destination IP before the host egress queue. ACKs use their actual
local endpoint too. Receive counts are offered traffic, not proof of delivery.
Ranges share one dictionary across send/receive and all protocols. No flow or
source-destination pair is inferred from these totals.

Traffic is measured in one-second windows. The existing >10% change threshold,
small-value floor, next-second repeat, zero stop, and ten-second refresh policy
remain. Heartbeats distinguish quiet windows from missing reports. Intermediate
held values are estimates. `print --detail` shows both directions, packets and
bytes, per second and protocol; normal output includes full-run protocol totals.

All integers below are little-endian. IPv4 addresses are full 32-bit values.

| Record | Header including tag | Repeated row |
|---|---|---|
| 30: network traffic | tag u8, switch u8, second u16, count u8 (5 B) | IPv4 u32, prefix u8, class u8, packets u16, bytes u24 (11 B) |
| 31: saved dictionary extension | tag u8, first ID u8, count u8 (3 B) | IPv4 u32, prefix u8 (5 B) |
| 32: saved traffic | tag u8, switch u8, second u16, count u8 (5 B) | range ID u8, class u8, packets u16, bytes u24 (7 B) |

Class low bits: 0 other, 1 TCP, 2 UDP, 3 ACK, 4 new connections. Bit 0x40
means receive; bit 0x80 means an unnumbered send. New connections remain a
separate source-side statistic. TCP and UDP counters exclude ACK packets.

The initial CUSTOMERS record seeds the dictionary. New mappings and their first
referencing traffic are written atomically, respecting the log cap and burst
reserve. Thus full addresses add 4 B per network cell; saved cells retain their
7 B size, plus 5 B per new range and 3 B per extension batch. Tag 26 remains LATENCY_DELTA; tags 33–36 remain
burst records; all older traffic tags retain their old interpretation.

## Bounds and tradeoffs

Known addresses use the startup longest-prefix table. Absent addresses use exact
/32 identities, not guessed /24s. A two-way register table holds 64 unknown
(IP, protocol, direction/sequence-class) keys per switch with up to 39 startup
ranges, or 16 keys for larger contracts. Hashing includes the local port; the
controller combines duplicate endpoint keys before applying compression.

Collisions count in an explicit unresolved bucket (network prefix 255, saved
ID 0), preserving volume and class without assigning a false address. The
printer warns when this bucket has traffic. This is bounded discovery, not a
complete host inventory. New-connection counts for unlisted sources also use
ID 0. Dictionary IDs stop at 255; beyond that, full-address raw records are
saved, but the current range-ID printer reports its 255-range limit explicitly.

To fit the additional identity counters, packet-size sampling uses 4 samples
per range/window through 39 startup ranges, 2 through 55, and 1 above that.
The timer regression covers 39/55/63 ranges, 16 host ports, all unknown-key
exports, and 64 active traffic slots. It is a sparse-workload envelope, not a
4096-byte guarantee under arbitrary traffic.

LINK and ROUTE counters share one TinyVM resource to retain the eight-stage
limit. `build.rs` assembles feature-specific TinyVM programs on the build host;
WASM deserializes the correct program for its contract size. This avoids
spending switch setup fuel on assembly. Native tests use the same assembler.

Validation on `worlds/truth-like/run1.toml`: 58,384 B at load 1 and 60,421 B at
load 3; no controller failures, rejected cap writes, or export/size violations.
The coverage audit still detects missing report seconds in this lossy world
(besides the planted S5 outage). These runs do not establish lossless telemetry.

After integration with the branch's latency compression and report batching,
the load-1 validation log is 45,364 B and fully decodes. The controller
completes without a failure. The figures above describe the isolated build.
