# Run 3 egg logging: design

Changes to `examples/our_logger` for truth run 3, on branch
`abatra/run3-egg-logging`. Truth run 3 is our last full view of the
world with every egg on, so the logger should spend its log on the
questions runs 1 and 2 left open.

Marked **(decided)**: settled with the team. Marked **(my call)**:
the designer's choice; challenge it before building if it looks wrong.

## Goals

1. **One-way UDP senders:** for every customer that sends UDP and gets
   none back, log where it goes and how many hosts send it. Run 2's
   Home users flood (2,500 pkt/s to Fastly, 15 to 29 s) is the target
   case. Jane Street, the Fortnite player and Mapper also match, and
   stay in as comparisons **(decided)**.
2. **Fortnite-like pauses at 100 ms:** a UDP sender that goes silent
   between busy seconds gets its sending logged per 100 ms, to measure
   the pause interval exactly. Run 2's Fortnite player cycles 4 s on,
   1 s off, then a double second.
3. **Repeated sequence numbers:** count, per sending customer per
   second, packets that repeat a flow's sequence number. Count echo
   copies and TCP retransmits separately; log both **(decided)**.
4. **Per-camera-host loss:** packets sent against ACKs returned, for
   each camera-like sender.
5. **Camera-like flows at 100 ms:** every steady TCP sender gets its
   sending logged per 100 ms, using the broad rule (decided; see below).
6. **Room for all of it:** stop writing per-port LINKS records (tag 14
   and its short form) but keep the `links` feature, since it sets the
   64 KB cap and feeds bursts and drop bursts. Keep LATENCY **(decided)**.

## Non-goals

- New detectors or claims. This branch only logs.
- Changes to other existing records.

## Anti-goals

- **No addresses:** don't pick any target by address or prefix. Every
  rule picks by behaviour **(decided)**. Claim runs reshuffle addresses,
  and run 3 may not match runs 1 and 2.
- **No lost records:** don't let new records push LATENCY or
  end-of-run records past the cap.
- **No broken program:** don't break the data-plane program's
  stage, instruction, or timer limits. A rejected program logs
  nothing.

## Constraints

### Log budget

Truth runs cap the log at 65,535 B. Run 2's log was 50,490 B:

| Kind | Bytes |
|---|---|
| local_traffic | 19,002 |
| links (dropped by this design) | 9,691 |
| latency (written last, into the room left) | 8,380 |
| pairs | 5,188 |
| routes, low_ttl_hosts, size_quartiles, drops, others | 8,229 |

Without links that's 40,799 B, which leaves about 24.7 KB free.

### Data-plane limits

- **Stages:** at most 8 (`MAX_STAGES`, [src/tinyvm.rs:301](../../../src/tinyvm.rs)).
  With the default features (switch, links, routes, ttl) the logger
  already uses all 8. See the stage-count assertion in
  `the_program_assembles_and_fits_a_timer`.
- **Instructions:** at most 64 per stage.
- **Timers:** every timer carries every counter array and must fit in
  4,096 B (same test).
- **Punts:** 80 events/s per switch in the truth-like worlds,
  shared with the keepalive punts that feed LATENCY.

### What a packet tells us

- `flow_id` and `app_id` read 0. Apps leave `src_port`/`dst_port`
  unset. So a flow is (ip_src, ip_dst, ip_proto).
- Sequence numbers ([src/flow.rs](../../../src/flow.rs),
  [src/app.rs](../../../src/app.rs)):
  - Every customer data packet carries one. The first is 0 and the
    rest count up.
  - TCP senders resend what isn't ACKed in time. The timeout is
    100 ms before the first RTT sample.
  - UDP is never resent.
  - `echo` sends every data packet twice in the same tick, with the
    same sequence number.
  - A multi-host app sends from its hosts in turn, sharing one
    sequence counter.

### Timing

- The controller ticks every 100 ms (`TICK_NS`) and gets every counter
  each tick. So 100 ms series cost log bytes only, not data-plane work.
- Reports go out every 2 s, staggered by switch.
- The run is 40 s (`RUN_NS`).

## Design

### Item 1: one-way UDP senders

**What we can already see:**
- Per-second UDP sent and received per customer (tag 18) already
  identifies the senders after the fact.
- The unnumbered split already shows whether their packets are
  numbered.

**What's missing:** where they send and from how many hosts. Run 2's
PAIRS (tag 6) shows no new pair from Home users at 14 to 15 s, when
the flood starts. A pair is new once per run whatever its protocol, so
the flood apparently reused (host, destination) pairs its TCP traffic
had already used in 0 to 3 s.

**Mechanism (my call):**
- **Key UDP pairs separately:** mix ip_proto into the seen-pair
  register's index for UDP packets only. A UDP pair is then new even
  if the same hosts already talked over TCP.
- **Log them under their own tag:** new UDP pairs get a new tag with
  PAIRS' layout. Tag 6 keeps its meaning.
- **Exact counts survive lost punts:** the new-connection counter for
  the customer (class `new`) also counts these pairs in the data plane.
  So the number of new UDP pairs per customer per second is exact, even
  where the 80/s punt budget loses some of the punted addresses (the
  flood onset can open ~160 at once).
- **Replaces the earlier plan:** this replaces the per-10 s
  top-8-destinations record discussed earlier. It logs every UDP pair,
  which covers the four one-way senders, and we pick the one-way ones
  offline.
- **Expected cost:** under 1 KB. UDP pairs are few in runs 1 and 2,
  and each is 8 B once per run.

**Side effect to accept:** UDP senders' new-connection counts rise
slightly, since their UDP pairs now count apart from their TCP pairs.

### Items 2 and 5: 100 ms series

**Controller only. History kept:**
- The controller keeps, for every customer slot and class at its
  switch, the last 40 s of 100 ms packet deltas.
- That's 400 bins per slot, in memory; nothing is logged until a slot
  is picked.
- When a slot is picked, its history from 0 s goes out too, so a late
  pick still has the start of the run.

**Rules:**

| Item | Picks a slot that... | Run 2 result |
|---|---|---|
| 2, Fortnite-like | sends UDP, with a second of 0 packets between two seconds of at least 20 packets each | the Fortnite player only |
| 5, camera-like (broad, decided) | sends TCP data every second for 10 s in a row, at least 20 pkt/s on average, with a per-second standard deviation under 30% of its mean | 17 series: both cameras, Netflix, Offsite, Ledger, Vault, 5 Cloudflare hosts, Cloudflare users, Home users, Fastly host, Amazon Prime member, Login, one unknown S7 sender |

The run 2 result for item 5 was checked over 1 to 38 s. The 10 s
online version is my call and may pick a few more series.

**Details (my call):**
- **Once picked, a slot logs to the end of the run.**
- **Each bin is a sent-data packet count, 1 B, saturating at 255.**
  Packet sizes don't change partway through a flow in runs 1 or 2, so
  each picked slot logs its mean packet size once, and bytes =
  packets × size. That answers the "Fortnite sent bytes" question.
- **Records go out with the 2 s reports:** one record per picked slot
  per report, holding twenty 1 B bins.
- **Cap per switch:** at most 12 picked slots per switch. Run 2's
  busiest, S7, would pick 9.
- **Cost:** about 500 B per slot per run with headers. 18 slots is
  about 9 KB.

### Item 3: repeated sequence numbers

**Counted at the sender's own switch,** on data packets coming in from
its host ports. ACKs are not counted. Nothing can be reordered before
that point, so the shuffle egg can't fake a repeat.

**Data plane:**
- A register array is indexed by a hash of (ip_src, ip_dst,
  ip_proto). Each slot packs a check tag and the highest sequence
  number seen.
- For a packet with a nonzero sequence number:
  - **Tag mismatch:** overwrite the slot. No count, so a collision
    costs a missed repeat, never a false one.
  - **Sequence number equals the stored one:** a same-sequence repeat.
  - **Sequence number below it:** a lower-sequence repeat.
  - **Above it:** store it as the new highest.
- The two repeat kinds count against the sending customer. Reusing
  the existing customer counter with two new class offsets, as the
  unnumbered split does, keeps it to no new counter array (my call).

**Reading the counts:**
- **Same sequence:** almost all echo copies. A TCP resend of its newest
  packet with nothing sent in between lands here too; it's rare.
- **Lower sequence:** TCP retransmits, or something planted.

**Controller:** log both counts per customer per second, nonzero only.
Cost is about 2 KB, mostly TCP retransmits on lossy paths: Cam-A, and
S12 to S13 flows.

**Flow identity (my call):** punt the first repeat of each flow once,
using a flag bit in the register slot. That gives the flow's addresses
and protocol, for a few dozen punts per run. Drop this part if it
doesn't fit; the per-customer counts are the point.

**Stage budget:** all 8 stages are in use. Fold this into existing
stages, within their instruction and memory-resource limits, and keep
the timer under 4,096 B. **If it can't fit without removing an
existing feature, stop and ask the team which to give up.**

### Item 4: per-camera-host loss

No new records (my call). Loss = sent data packets minus ACKs back,
both per second at the sender's switch, already in tag 18. ACKs are
one per delivered data packet. Sent includes resends, so this is loss
per transmission.

Run 2: Cam-A sends 164/s and gets 51/s ACKed, which matches the 2,122
of 6,786 delivered.

**Limitation:** this is per customer. Each run 2 camera is one host
sending to one peer:
- Cam-A: 10.31.27.44 to 10.59.113.214
- Cam-B: 10.19.251.119 to 10.17.224.158

So per customer is per host there. A multi-host camera in run 3
would be summed.

### Item 6: dropping LINKS records

Stop emitting LINKS records and their short form. Keep everything the
`links` feature gates, including the C_LINK counters that bursts use
and the 64 KB cap. Update the tests that expect a LINKS record.

### Staying under the cap

- **LATENCY's room:** the logging switch already writes LATENCY last,
  into the room left. New record kinds must leave it.
- **Reserve:** write a new-kind record only while the log plus a
  10 KB reserve stays under the cap. Run 2's LATENCY was 8,380 B.
- **Order:** 100 ms series stop at the cap less 12 KB, before the other
  new kinds, which stop at the cap less 10 KB. Series are the largest
  and least essential.

## Budget

| Item | Est. bytes |
|---|---|
| Existing records without LINKS (run 2) | 40,799 |
| 1: UDP pairs | < 1,000 |
| 2 + 5: 100 ms series, ~18 slots | ~9,000 |
| 3: repeat counts and first-repeat flows | ~2,000 |
| 4: per-host loss | 0 |
| **Total** | **~52,800 of 65,535** |

## Testing

- **TDD, per the repo's rules:** each item's tests sit in the file that
  implements it (small new submodules, e.g. `fine_series.rs` and
  `repeats.rs`).
- **Unit tests:** the selection rules. Feed each rule run 2-shaped
  counter sequences and its near misses:
  - for item 2: a steady UDP sender, a 2 s burst, and a sender that
    stops for good;
  - for item 5: an on/off sender (3 s on, 1 s off), a late starter,
    and one that stops at 18 s;
  - for item 3: echo, retransmit, a flow-hash collision, seq 0, and
    ACKs.
- **Program limits:** `the_program_assembles_and_fits_a_timer` must
  still pass: 8 stages at most, and the timer at most 4,096 B.
- **Replay:** run the logger on `worlds/truth-like/run1.toml` and
  check `scripts/stress-check.py --cap 65536` passes. Teach it the new
  tags. Then confirm:
  - the series pick the cameras and the Fortnite player;
  - the repeat counts show Cam-A's retransmits;
  - the log ends under the cap with LATENCY intact.

## Left to the builder

- Tag numbers and exact record layouts (document them in `lib.rs`'s
  header table).
- The hash and register size for item 3.
- Where in the existing stages item 3's instructions go.
- How the controller stores the 100 ms history.
