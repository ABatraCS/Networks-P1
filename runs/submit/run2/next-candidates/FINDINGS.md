# Next detector candidates after claim 16

Read-only investigation of both archived truth logs, November 5, 2026.
No claim was submitted. Existing claim artifacts and bookkeeping were not edited.
The current ledger has 11 wins, 108 points, 14 claims remaining, and one
unknown easy egg remaining. Candidate difficulty is not established.

## Recommendation: investigate the Fortnite player's periodic catch-up first

Run2 identifies `10.42.152.200/32` at S2, sending 200-byte UDP packets.
Its reconstructed one-second counts repeat:

```
second within cycle:    0    1    2    3    4
observed packets:       0   94   47   47   47
ordinary on/off:        0   47   47   47   47
```

Quiet seconds are 0, 5, 10, 15, 20, 25, 30, 35; following seconds have
93-94 packets. The seven complete cycles contain 233-235 packets each:
99.15%-100% of five seconds at the ordinary 47-packet/s rate. The surrounding
Fortnite /24 keeps sending about 273-274 packets/s throughout. This is
traffic apparently deferred and recovered, not merely absent traffic.

The explicit records independently contain the repeated zero stops at
5/15/25/35, the 93-94-packet restart bins, and the following 46-47-packet
bins. At ten-second boundaries the decoder resets held state, rather than
inventing silence from a missing switch report. All 39 S2 traffic seconds
are present.

**New supporting clue:** the player's zero-byte startup announcement itself
is recorded in bin 1, together with its apparent sequence-zero data packet
and two new-pair counts. Every other recorded nonzero zero-byte announcement
in run2 is in bin 0. This is unlike Sync, which announces at startup and
only delays application data. In the supplied application code announcement
precedes the flow tick and is independent of on/off demand.

Thus holding/releasing traffic at or before the sender's S2 ingress is a
stronger hypothesis than ordinary on/off demand. The log cannot distinguish
application scheduling from host-side buffering, or prove packet creation
times, exact pause width, duplicates, or sequence continuity. A deliberately
scheduled double-rate burst is still an alternative explanation. Do not
call this a proven lag switch or an established egg.

Run1 does not identify the player separately. Its first 15 seconds of S2 UDP
aggregate are:

```
309 383 344 346 343 | 307 382 346 343 344 | 307 384 343 345 347
```

This corroborates the five-second dip/excess under lower load, but cannot
independently assign it to the same /32. Run2's native Rust printer agrees
with the Python reconstruction: 1,829 UDP packets total for this player.

### Local mechanism control

`flow-controls.rs` imports the real `src/flow.rs`, uses UDP (no retransmits),
200-byte packets and 47 packets/s, and records 35 seconds. It exercises:

- Constant demand: `[47,47,47,47,47]`, 1,645 packets.
- Ordinary 4-second-on/1-second-off demand: `[0,47,47,47,47]`, 1,316 packets.
- A repeated one-second `paused_until`: the same reduced-count pattern.

The observed first 35 seconds total 1,641, close to the constant demand,
despite seven silent bins. This is a direct engine comparison, not a
complete network/logger simulation or hidden-grader validation.

Reproduce:

```
rustc --edition=2024 runs/submit/run2/next-candidates/flow-controls.rs -O -o /tmp/next-candidate-flow-controls
/tmp/next-candidate-flow-controls
```

### Concrete next detector design to validate

Instrument local UDP sources at S2 using exact source-IP keys and bounded
100-ms counters, preserving explicit coverage/missing-window flags. Exclude
announcements from data counts but separately retain their first timestamp.
Count packets and bytes; record first data and first nonzero sequence times.
Per-host-port aggregate alone can combine multiple source addresses.

Look for repeated quiet intervals followed immediately by excess traffic,
with the excess approximately replacing the missing baseline volume and
ordinary steady traffic between events. Use relative rates rather than
literal 47/94 counts or a hardcoded address. Find the phase; do not require
exact whole-second alignment. Keep UDP and the observed recurrence as the
initial hypothesis, then challenge which details matter in controls.

Required controls before packaging: ordinary on/off, a pause without recovery,
a scheduled extra burst without a preceding gap, a single event, another
customer doing the same thing, shifted phase and changed rates, shorter and
longer gaps, source collisions, dropped reports, and packet duplication.
Do not turn every lookalike into a positive or assume our choices match the
hidden egg's near misses. An exploratory scan in `scan-catchup.py` finds this
source and both Syncs on a broad quiet-then-surge test; cycle-volume recovery
separates Fortnite from Sync (Sync only ~41% on that five-bin comparison).
This scan is not a production detector.

## The 21k zero-or-missing bucket is mostly understandable server behavior

Packets are counted once at source ingress; ACKs and zero-byte announcements
are separate from the 21,205 TCP data packets. Counts between explicit updates
are held estimates, not an exact packet ledger.

| Endpoint/group | Received TCP | Sent TCP | ACKs sent | ACKs received |
|---|---:|---:|---:|---:|
| Fastly at S7 | 3,354 x 200 B | 3,354 x 200 B, all zero/missing | 3,354 | 0 under this endpoint |
| Cloudflare users at S2 | 17,072 x 1,000 B | 17,074 x 100 B, one zero/missing | 0 | 17,073 |
| Login server at S8 | 1,210 x 100 B | 559 x 100 B, all zero/missing; stops at bin 18 | 1,220 | 0 |

Fastly's per-second reconstructed received/sent TCP packet counts match in
all 39 bins. The five individually visible Cloudflare response sources have
10,657 zero/missing packets; their response counts closely match their own
incoming requests (19 differing active bins, each only one packet apart).
Cloudflare's eight recorded non-self response pairs all have reversed request
pairs. Its clients generate no ACKs for the returned data. This supports
unnumbered replies, rather than thousands of restarted streams.

The server response mechanism in the hidden world is not public. The local
`App::deliver` acknowledges `Some(0)` but not `None`, so the absence of client
ACKs is additional evidence for missing sequences under that implementation.
This is not proof that the hidden server uses the open-loop generator.

Fastly's pair log is incomplete: 119 distinct response pairs and 162 request
pairs, with 21 response pairs lacking a recorded reverse request. All responses
are to Home users. Do not repeat the older claim that every response has a
recorded preceding request. First-pair hash collisions and sampled punts make
absence from PAIRS weak evidence; totals support the request/response reading.

The 6,590 unresolved S7 zero/missing TCP packets average 978.88 bytes. The
earlier `FASTLY_MAP_AUDIT.md` reports specific overflow buckets for Cloudflare
and Akamai sends; that prior archived-WASM probe was not rerun here because
its /tmp artifacts are no longer present. The logger's fallback preserves
protocol/sequence class while losing endpoint identity. Do not interpret
this aggregate as a separate mysterious sender or assign it all to Cloudflare.

### Correct an important premise in older odds notes

`src/sim.rs::harness_ingress` deliberately assigns synthetic sequence numbers
to the observation copy of planted packets. The packet actually delivered
to the application can remain unnumbered and unacknowledged. Therefore:

- Observed nonzero sequence does NOT establish ordinary background traffic.
- Observed zero/missing sequence does NOT identify an egg.
- Packet/ACK imbalance alone does NOT establish loss.

The old `ODDS.md` argument dismissing Home users' UDP because it is numbered
is unsupported by the supplied simulator. Claim 7's failure also does not
establish that a more specific behavior is background. Neither observation
is enough to justify another claim without new discriminating evidence.

## Priority after this audit

1. **Fortnite periodic interruption with catch-up:** strongest unclaimed
   observable pattern; implement and challenge a focused detector next.
2. **Sync's delayed first data:** still plausible, but ordinary scheduled
   startup directly reproduces the central behavior. Validate as a separate
   hypothesis; do not merge it into the Fortnite rule.
3. **Home-users timed UDP:** potentially worth revisiting; the prior broad
   claim failed. Follow-up on November 6 recovered the physical destination
   from ROUTES: at S2, customer 28's data mask is 8 (port 2 toward S7);
   at S7 it is 64 (host port 101), at seconds 0/10/20/30 with no reported
   change during the burst. Data routes combine TCP and UDP, so a distinct
   UDP egress port would add a bit or change this mask. Host port 101 is
   Fastly's attachment, also used by the ordinary Home-users TCP requests.
   Thus the destination endpoint counter loses its IP identity, but the
   source-keyed route retains the destination port. This identifies the
   Fastly attachment; it does not independently establish that every UDP
   packet targets `.8` rather than another address on that same application
   port. No transport destination-port numbers were recorded.
4. **A third truth run's instrumentation:** repeated sequence values per source,
   TTL maximum/distribution, and small-flow 100-ms bins would expose evidence
   the present logs cannot supply. Fix class-specific endpoint table collisions.
   Do not spend the last truth run merely to remeasure known link eggs.

Do not pursue a generic unnumbered-packets detector. Vault's two and Ledger's
three initial zero-bucket packets/ACKs alone cannot distinguish duplicate
generation from startup retransmissions; they are instrumentation leads only.

## Evidence and reproducibility

Run `python3 runs/submit/run2/next-candidates/audit.py` and then
`python3 runs/submit/run2/next-candidates/scan-catchup.py` from the repository.
`summary.json` contains hashes, full decode sizes, and switch-second coverage;
`traffic-explicit.csv` preserves actual records including zero stops;
`traffic-held.csv` labels carried estimates; `pairs.csv` and `totals.csv`
preserve the connection and endpoint evidence. Both logs fully decode
(64,509/64,509 and 50,490/50,490 bytes).

Source checks: `examples/our_logger/src/addressed.rs` is unchanged from archived
run2 commit `3994ac8`; zero/missing is selected by the actual `seq == 0` test,
not inferred from endpoint type. `App::tick`, `App::deliver`, `Demand::at`,
`FlowEngine::tick`, and `harness_ingress` were read directly. The native printer
agrees with key endpoint totals. No hidden-world configuration was available.
