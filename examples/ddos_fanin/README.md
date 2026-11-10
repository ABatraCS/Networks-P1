# ddos_fanin: many-to-one UDP flood at S7 (Egg 11)

A copy of the rule another team won Egg 11 (DDoS) with. **Won as claim
17 (Nov 7, 2026): Egg 11 · Traffic · Cloudflare DDoS**
([RESULT.txt](../../runs/submit/claim-ddos-fanin/RESULT.txt)). The module doc in
[src/lib.rs](src/lib.rs) is the design; this page is the summary and the
evidence.

## Rule

Some destination bucket gets at least **600 UDP packets/s** from at least
**8 source slots**, for **6 consecutive seconds**. Every logged second in
the span must pass, and at most **one** second may be absent from the
log.

- Bucket = low 4 bits of the destination address; slot = low 4 bits of
  the source address [user, copied].
- Counted at **S7 host egress**: UDP that S7 sends out a host port
  [user]. Truth runs 1-2 put the flood's target on an S7 host.
- "Missing" means not logged, not "logged and failing" [user]. A logged
  second with no packets for the bucket fails.
- No baseline, packet-size, reply or dominance test [user, copied]. A
  steady flood all run counts.

## Logger (`src/switch.rs`)

- Only S7 gets a program: one TinyVM stage counting UDP with
  `harness_egress >= 101` into `c1[(dst & 15) * 16 + (src & 15)]`
  (256 counters).
- Each whole second the controller reads the counters, takes differences,
  and logs one record per second: `[0xdf, second u16, n]` plus
  `n x [bucket, packets u32, slot map u16]` for buckets with any UDP.
- Missing counters, or a counter going backwards, leave that second
  unlogged. The detector reads that as missing, never as zero [claude].
- Log size is at most 4 + 7 x 16 = 116 B/s, about 4.5 KB for 39 s. The
  largest seen is 1,052 B. The cap is 24,576 B.

Real-network analogue: per-destination-prefix flow counters at the
victim's edge router (NetFlow/IPFIX aggregated by destination, with a
source-diversity sketch), polled each second as FastNetMon-style
volumetric detectors do.

## Validation

- **Unit tests:** 21 with the switch feature, 14 detector-only. They
  cover thresholds at 599/600 packets and 7/8 slots, 5 vs 6 seconds,
  one vs two unlogged seconds, cut and foreign-byte logs, the branch
  targets and the 4,096 B timer ABI.
- **Worlds:** `worlds/ddos-fanin/` has 20 worlds x 3 loads, from
  `scripts/make-ddos-fanin-worlds.py`. 60 of 60 are right.
- **Trace audit (`src/bin/audit.rs`):** each run's ledger is rebuilt from
  the simulator trace: S7 UDP ingress joined to host-port egress or
  port drop. It matched the decoded log exactly in all 60 runs.
- **Crash check:** practice truth runs a, b and c moved onto the grid, at
  loads 1.0, 1.25 and 1.5. All 9 exit 0, with 156 B logs and detect
  false.
- `make check-ddos-fanin` reproduces all of it, auditing two of the
  runs.

Closest worlds on each side of each boundary (busiest bucket-second):

| Part | Weakest yes | Closest no |
|---|---|---|
| Rate (600/s) | run04 at 1.0: 700/s | run12 at 1.5: 450/s |
| Slots (8) | run03: exactly 8 | run10: 7; run11: 1; truth-like run20: 2 |
| Span (6 s) | run05: 7 s off the second boundary | run13: 4 s; run18: 4 s + 1 quiet + 4 s |
| Place | all yes worlds: S7 host | run16: S7 transit only, 0 counted |
| Protocol | UDP | run17: TCP, 0 counted |

The 600/s and 8-slot thresholds are copied, not set from margins. run03
and run10 sit right on the slot boundary on purpose.

## Limitations

- Truth logs do not carry this record format, so the detector cannot be
  replayed on `submissions/run*/team.log`. Truth evidence is in
  `submissions/egg-hunt-nov6/CANDIDATES.md` #1: 2,000 and 2,500 pkt/s
  from about 155 Home users hosts (all 16 slots, inferred) for 15 s.
- Buckets are coarse. Two S7 hosts sharing low bits add up (run06 is a
  yes), and many attackers on 7 residues count as 7 slots.
- If the hidden flood targets a host outside S7, this logger sees
  nothing.
- The truth-like world (run20) carries run 1's flood as first guessed:
  about 2,000 pkt/s of UDP into bucket 1 for 15-30 s, from 2 slots
  ("Fortnite player" at S2 to Mapper's target). Only the slot test
  keeps it out.
