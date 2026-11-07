# Run 3 packet histories and attribution

`fine_series.rs` uses tag **50** for network reports and plain log records.
Collector-compressed camera records use tag **53**, as specified below.
All fixed-width integers are little-endian. Packet counts use
`bursts::{encode_count, lower, range}`: zero is exact zero, nonzero codes are
ranges, and 255 is an overflow lower bound. A count code is never an exact
packet count merely because it fits in one byte.

A `bins` field is `[length u8][ceil(length/8) validity bytes][length count codes]`.
Bit `i % 8` of validity byte `i / 8` identifies a covered observation. Invalid
bins have a canonical zero payload byte but mean **missing**, not zero packets.
Unused bitmap bits must be zero. Decoders reject malformed or truncated records.

| Subtype after tag 50 | Remaining fields |
|---|---|
| 0: Fortnite-like UDP | `switch u8, app_port u16, first_bin u16, flags u8, bins` |
| 1: optional link candidate, network only | `switch u8, port u16, peer_switch u8, relevant u8, offered bins, incoming bins` |
| 2: optional paired directed link | `from_switch u8, from_port u16, to_switch u8, to_port u16, flags u8, offered bins, far_end_arrival bins` |
| 3: final production coverage | `switch u8, cutoff_bin u16, UDP_selected u16, UDP_rejected u16, camera_IPs_admitted u16, camera_IPs_rejected u16, flags u8` |
| 4: camera source IP at an observation switch | `switch u8, source_IP u32, flags u8, emitted bins, host_offered bins` |
| 5: compact unavailable camera observation | `switch u8, source_IP u32, flags u8`; both 100-bin arrays are missing |

Flags are 1=final, 2=truncated, 4=incomplete. Each UDP record holds at most
20 bins. Camera records hold 100 bins with fixed nominal labels `[15 s,25 s)`.
A camera subtype 4 record is 236 bytes (200 count bytes, 26 validity bytes,
and ten other bytes); subtype 5 is eight bytes. Final coverage is 14 bytes.

Camera source IP is preserved at **both** observation points. `emitted` counts
source-host ingress at the named switch. `host_offered` counts packets carrying
that same source IP offered to a destination-host egress queue at the named
switch. It is not confirmed host receipt. Match records across switches by
source IP and the common time window. An unavailable opposite observation on a
switch remains missing; it is not the reverse-direction series or an ACK count.

The optional link representation similarly pairs queue offers at one endpoint
with incoming arrivals at the other endpoint. Peer switch 255 or peer port 65535
means unresolved. Link aggregation cannot attribute individual camera loss.
The integrated run3 profile currently uses the per-IP representation.

## Selection, timing, and delivery

Selection uses exact cumulative-counter deltas before encoding. The UDP rule
requires at least nine consecutive covered zero-packet 100 ms bins between
covered ten-bin windows containing at least 20 packets each. Windows need not
align with integer seconds. Either activity window may include covered quiet
padding, provided at least nine covered quiet bins still separate the windows.
This permits a final observed 20-packet burst to qualify without fabricating
future observations. Both activity windows must contain ten already observed,
covered bins. Missing bins break coverage; a permanent stop or never-active
sender does not qualify. Historical qualifying windows remain valid when later
samples are missing. Selection is checked every 100 ms and keeps the deterministic cap.
The general camera qualification rule requires ten consecutive nonzero TCP seconds, mean at least
20 packets/s, and population standard deviation strictly below 30% of the mean.
Counter resets, missing snapshots, and gaps invalidate the affected deltas;
recovery establishes a new baseline before claiming a covered interval.

UDP selection is sticky, bounded to twelve source app ports per switch, with
stable port order resolving simultaneous qualification. Retrospective history
is delivered in bounded, round-robin chunks, so a small report budget cannot
starve higher-numbered sources. Final-drain status describes **production**;
it does not acknowledge network delivery or override collector log-cap status.

The integrated camera controller reserves two slots for S6 p101 (Cam-B) and
p102 (Cam-A), using the smallest learned source IP with observed TCP data on
each attachment. These reservations bypass steady-traffic qualification. During
seconds 10–12, S6 reports the attachment mappings (tag 51/subtype 14), and switches
propose general candidates from qualifying app ports. At 13 seconds the collector
freezes at most six general IPs, ranked by exact ten-second source score with IP
ties, plus the two resolved reservations. Reserved IPs do not consume general
slots. Missing reservations stay empty, and the collector logs their status.
Later discovery cannot repoint a frozen slot. A general score belongs to the app
port, not necessarily the individual IP. Selection uses fixed physical camera
attachments but no hardcoded camera IPs. Stable
camera slots install once. Until a side's counter has been observed positive,
its installation/coverage remains unknown; its first positive snapshot is a
baseline, and subsequent adjacent observations can establish exact zero deltas.

Bin labels are nominal 100 ms simulation-time boundaries. Tag 51 cumulative
records carry the actual offset within the nominal tick. `TimingBounds` records
bound sampling offsets per switch; missing callbacks still remain missing.
The integrated measurement cutoff is 39 seconds, leaving final report delivery
time. Fine histories leave a 12 KiB log reserve; production-final coverage is
higher priority. The collector separately reports skipped log records.

## Attribution records and printer

Tag 51 subtype 10 (`Rows::SourcePorts`) exports full source-IP/app-port mappings.
Its common header is `51, kind u8, switch u8, tick u16, offset_ns canonical u64 varint,
row_count u8`, followed by `source_IP u32, app_port u16` rows.
Mappings are observations, not volume allocations: basic port totals aggregate
all source IPs sharing that app port. Missing mappings must remain unresolved.

The printer displays cumulative cutoffs including nanosecond offsets, count
ranges and missing bins separately, and destination volume as a tracked
contribution since installation. `--detail` prints every history count range.
It never presents host-egress offers or ACK deficits as exact delivered/lost
packets.

## Validation

Run the module, controller, and printer checks with:

```sh
cargo test --manifest-path examples/our_logger/Cargo.toml --features run3 fine_series
cargo test --manifest-path examples/our_logger/Cargo.toml --features run3 --bin print
```

The controller suite includes a real TinyVM demonstration: two learned camera
source IPs on distinct app ports, serialized global selection delivered to a
remote receiver, source emission counters, and remote host-queue offers. Both
100-bin windows are checked against generated packet counts. This validates
observation semantics; it does not establish actual host delivery or hidden-egg
coverage.

## Collector address compression

Network history reports keep the original tag 50 and full source IP. The
collector may write CameraIp subtype 4/5 using tag 53 and its shared 512-IP
log dictionary. Counts, masks, flags and timing are unchanged. Decode records in
log order with their preceding dictionary context; the decoder restores the
original full-IP CameraIp record. See [RUN3_DICTIONARY.md](RUN3_DICTIONARY.md).
