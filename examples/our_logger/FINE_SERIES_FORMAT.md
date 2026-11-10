# Run 3 packet histories and attribution

`fine_series.rs` uses tag **50** for network reports and plain log records.
Collector-compressed camera records use tag **56**, as specified below.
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
| 6: explicit camera reference window | `switch u8, source_IP u32, first_bin u16, flags u8, emitted bins, host_offered bins` |
| 7: attachment class history | `switch u8, app_port u16, direction u8, class u8, first_bin u16, flags u8, covered_total u64, compressed_bins` |

Flags are 1=final, 2=truncated, 4=incomplete. Each UDP record holds at most
20 bins. Each selected UDP attachment emits at most 200 contiguous bins. Legacy
camera records hold 100 bins with fixed nominal labels `[15 s,25 s)`. New
subtype 6 carries explicit start and matching nonempty channel lengths up to 100;
the integrated reserved-IP reference uses 50 bins starting at tick 10.
A camera subtype 4 record is 236 bytes (200 count bytes, 26 validity bytes,
and ten other bytes); subtype 5 is eight bytes. A subtype-6 50-bin reference is
126 bytes. Final production coverage is 14 bytes. Subtype 6 is a full-IP record;
tag56 compresses the IP in subtypes 4/5/6, including this reference.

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


## Sync class histories (subtype 7)

The verified S1 p101/p102 attachments each retain [18,28) seconds at 100 ms in
both directions. Direction 0 is app ingress; 1 is host-queue offer at that same
source attachment. Class 0=other, 1=TCP data, 2=UDP data, 3=ACK. ACK kind takes
precedence over protocol. Reports/keepalives and zero-byte announcements are
excluded. This is attachment aggregation, not individual-IP attribution.

`covered_total` is an exact little-endian u64 sum of the covered deltas in this
chunk; missing intervals contribute no claimed count. Do not sum duplicate
chunks or derive exact proportions from logarithmic bin codes. A late initial
snapshot supplies a baseline, not retrospective volume. Counter resets, gaps
and missing snapshots invalidate affected deltas.

`compressed_bins` starts with an encoding byte. Encoding 0 is the existing
`bins` layout (length, validity bitmap, count codes). Encoding 1 is
`length u8`, followed by runs `[run_length u8, valid u8, code u8]` until exactly
that length is covered. Runs are nonempty; valid is 0/1; invalid payloads are
zero; adjacent equal validity/code runs are rejected as noncanonical. Unknown
modes, excessive lengths and truncated records are rejected. The writer chooses
RLE only when strictly smaller; packed encoding wins ties. Chunks hold at most
20 bins and carry explicit absolute start ticks. Final drain pads unavailable
parts of the nominal [18,28) window with missing bins and marks truncation.

The prefix including tag/subtype and exact total is 18 bytes. A packed 20-bin
chunk is 43 bytes; a constant RLE chunk is 23 bytes. Sixteen channels × five
chunks therefore cost at most **3,440 B**, or **1,840 B** for all-constant chunks,
before network envelopes. This replaces the earlier 2.5 KiB estimate. These
histories pass through the collector unchanged by its summary freeze.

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
stable port order resolving simultaneous qualification. The first qualifying
pause fixes a contiguous 200-bin sample. With `left` the start of the quiet
window after its preceding activity window and `recovered` the exclusive end of
the following activity window, use
`start = min(190, max(left.saturating_sub(100), recovered.saturating_sub(200)))`
and `end = start + 200`. Clamp to [0,390), preserve observed retrospective
coverage and do not wait twenty future seconds after late qualification. A
qualifying baseline/recovery outside the sample, or an early final cutoff, is
marked truncated. Existing missing-bin validity remains independent of truncation.
Retrospective history is delivered in bounded, round-robin chunks, so a small report budget cannot
starve higher-numbered sources. Final-drain status describes **production**;
it does not acknowledge network delivery or override collector log-cap status.

The integrated camera controller reserves two slots for S6 p101 (Cam-B) and
p102 (Cam-A), using the smallest learned source IP with observed TCP data on
each attachment. S6 sends bindings during ticks 1–5. At 0.5 seconds the collector
freezes the reserved prefix and rebroadcasts it through 1 second, permitting
counter installs before the reference starts. Missing reservations remain empty;
late discovery cannot repoint them. The two bound IPs receive [1,6) references
plus [15,25) main histories. General candidates receive only the main window.

During seconds 10–12, qualifying app ports propose general candidates. At 13 s
at most six append to the immutable reserved prefix, ordered by descending exact
ten-second score with IP ties. Existing slots are never reordered or reinstalled.
General app scores are not individual-IP volume. The first positive counter on
each side establishes its baseline; missing installs/sides remain unknown.
A real TinyVM/controller test follows discovery and serialized control delivery,
proves installs before 1 s and verifies both reserved IPs have all fifty reference
bins at source ingress and remote host-egress offers.

Bin labels are nominal 100 ms simulation-time boundaries. Tag 51 cumulative
records carry the actual offset within the nominal tick. `TimingBounds` records
bound sampling offsets per switch; missing callbacks still remain missing.
The integrated measurement cutoff is 39 seconds, leaving final report delivery
time. Fine histories leave a 16 KiB log reserve for the frozen summaries; production-final coverage is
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
collector writes CameraIp subtypes 4/5 and CameraIpWindow subtype 6 using tag56
and its shared 2,048-IP dictionary. Addresses are u16 IDs with no mode byte.
New four-byte IP definitions, with IDs implied by dictionary order, are prefixed
atomically in a tag57 frame. Historical tag54 definitions remain readable. Counts, masks, flags and timing are unchanged. Decode records in
log order with their preceding dictionary context; the decoder restores the
original full-IP CameraIp record. See [RUN3_DICTIONARY.md](RUN3_DICTIONARY.md).

The final paced artifact passes seven combined actual-WASM normal/pressure
replays, including strict camera coverage at 2× load and all 16 Sync channels.
See [TEST_RUNS.md](TEST_RUNS.md) for exact hashes, coverage and boundary controls.
Module/codec/native checks remain distinct from end-to-end evidence.
