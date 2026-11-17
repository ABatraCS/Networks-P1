# Peer heartbeats and evidence (2026-11-17)

This is a local switch implementation, not a signed agreement or a website
submission. The team selected 400 ms corroborated failure detection, all active
peer links, enrollment after two valid heartbeats, and recovery requiring both
heartbeats and probes. No routing-policy or settlement rules change.

## Sending, validation and trust

On each local border labeled `A4_PEER`, send an empty protocol-89 IP packet with
wire TTL 1 every 200 ms, subject to the existing injection budget. Other border
relationships do not participate. Periodic sends do not echo received packets.
The simulator decrements TTL before the pipeline, so the received TTL must be 0;
the packet must be 20 bytes with no payload, on an actual peer ingress, with
custom punt reason 89. Reject future, duplicate and >=400 ms delayed arrivals.
Peer packets never enter our internal hello/LSA handler.

Two valid distinct arrivals enroll a port for this run. This establishes
participation, not authentication, an SLA, or willingness to carry data. There
is no sequence number, challenge, or identity in the agreed empty payload.
Enrollment does not persist between rounds; the offline evidence does.

A register gate before punt admits at most one observation per peer port per
50 ms controller generation. Excess packets drop; malformed packets can consume
a slot. There is no per-packet response. The gate is replenished by a timer, not
by input traffic, and stops replenishing if the controller stalls. A flood can
still consume link/pipeline capacity and hide valid heartbeats. Its pre-punt
drops are **not counted** by the heartbeat logs; rejected controller observations
are a lower bound on malformed traffic, not total wire traffic.

This gate adds a fifth pipeline stage only to peer-facing switches. Other
switches keep four stages. The experimental `source-fairness` build already
uses all eight stages and retains its previous behavior without peer heartbeat
support. Ordinary controls and probes take budget priority over heartbeats;
heartbeats leave the existing 1,000-byte reserve available. Attempted and
budget-admitted sends are logged separately; admission does not prove delivery.

## Exact state transitions

The existing probes normally run every 100 ms. They use our own internal helper
and simulator TTL expiry before a foreign pipeline, so they do not require the
peer's program to cooperate. Existing trace-shape checks remain unchanged.

A local port is withdrawn on the first controller tick satisfying either:

1. Existing probe timeout: probe silence beyond 750 ms (or the larger timeout
   required for a large helper sweep), with a live internal helper.
2. Accelerated path: enrolled peer; both last heartbeat and last successful
   probe at least 400 ms old; a prior successful probe exists; helper live for
   at least 400 ms; two distinct helper budget-admission receipts newer than the
   last successful probe, with the latest at most 200 ms old; normal sweep
   timeout no greater than 750 ms.

Receipts are internal protocol-92 version-2 messages naming the target port and
admission timestamp. Foreign ingress, nonexistent targets, future/stale times
and malformed lengths are rejected. Missing receipts disable acceleration.
This is independent measurement machinery, **not cryptographic corroboration**.
The receipt also uses our budget and may be lost. Local probe congestion must
not itself count as corroborating missing replies.

The 400 ms is a silence threshold, not a guarantee of 400 ms from physical
failure; heartbeat/probe phase, controller delay and the 50 ms tick matter.
Fresh heartbeats cannot override the ordinary probe timeout. A peer that never
enrolls retains probe-only detection and recovery. Without a live helper,
silence remains unknown and does not initiate a new withdrawal.

For an enrolled peer, recovery requires a post-withdrawal successful probe AND
a post-withdrawal heartbeat, each younger than 400 ms. Either arrival order
works. **A peer can deliberately withhold heartbeats and hold a withdrawn port
down despite returning probes.** This is the selected recovery policy; no
heartbeat can independently restore it or keep it up against probe failure.

A heartbeat proves only inbound reception. Incoming customer traffic cannot
prove outbound health. A probe reply exercises a round trip, but silence alone
does not distinguish failure direction, congestion, dishonesty or instrument
failure. Neither signal proves end-to-end service or honest forwarding.

## Evidence and agreement review

Diary format 7 adds cumulative `peer_heartbeats.csv` (record 22) and
`peer_evidence.csv` (record 23). Heartbeats include switch/port/peer AS,
valid/malformed observations, attempts/admissions, last arrival and maximum
observed gap including current silence. Evidence includes last probe timestamp,
two latest admission timestamps, down/accelerated flags, helper availability,
withdrawal timestamp and probe age. Evidence timestamps of zero mean no known
observation (simulation starts at zero); heartbeat arrival uses explicit absence.
Existing records retain link changes, route-change counts, selected prefixes,
port relationships, RTT/rejected replies, queue drops and injection refusals.
In format 7 the RTT `sent` count means budget admissions, not scheduled attempts.

Snapshots occur on belief changes and about 1, 3, 5, 7, 9 seconds, then every ten
seconds. Changed rows carry absolute values, not deltas. Logs are not an exact
packet history. On switches with non-Tier-1 borders, one third of the byte share
is reserved for evidence; ordinary periodic logging stops at half the share.
Switches without such borders retain the old three-quarter periodic allowance.
`full` scopes are `periodic`, `ordinary` and `evidence` (legacy `all` still
decodes). Evidence can continue after ordinary logs stop. Each stop includes
omission coverage; later omissions may not be written. The AS cap stays 64 KiB.

Decode downloaded logs with `a4_diary`, preserving the originals and warnings.
To compare across rounds, create a JSON array manifest (paths relative to the
manifest file):

```json
[{
  "world": 1, "round": 3, "as_id": 5,
  "diary": "w1-r3-decoded",
  "statement": "statement-w1-r3.json",
  "readings": "readings-w1-r3.csv",
  "as_of": "time the source was downloaded, if known",
  "artifact_sha256": "hash of the exact manually submitted WASM, if known"
}]
```

```sh
python3 tools/peer_health/report.py --manifest cases.json --out peer-evidence.json
python3 -m unittest tools.peer_health.test_report
```

The report preserves world/round identity, input hashes, build headers,
logging limits, last evidence time, peer/port observations, official meter
epochs by direction/class, and actual settlement payments. It refuses duplicate
round identities and statements for the wrong AS. Missing heartbeat evidence
in older logs stays missing. Never infer zero incidents from an empty table.

Use this ledger for manual renewal, pricing and refund review alongside the
actual signed settlement, official failure log and replay. Chat binds nobody
(R15); customer meters and signed settlement code determine payments (R16–20).
Injected probes/heartbeats are not settlement-metered. Do not insert automatic
penalties for heartbeat silence. Record a partner's explanation separately from
observations; repeated weak delivery may inform future offers, but is not proof
of intent. No automated retaliation, agreement changes or messages are included.

`peer_caused_loss_dollars` is deliberately null: a meter's lost/late bytes and
Tier-1 fees do not establish the counterfactual caused by a peer. Company income
is competitive and nonlinear. This PR cannot retroactively quantify historical
heartbeat incidents for rounds that did not log them.

## Separate security follow-up

Investigate the suspected trace-reply forgery path in local
`src/wasm.rs::inject_from_wire` and simulator trace-reply handling. Source review
suggested caller-controlled packet kind can reach privileged reply handling;
this work does not reproduce, fix, or exploit it. Current shape checks are not
authentication. Do not claim local simulator hardening would protect a live
submission. If confirmed, prepare a course bug report for a person to submit
under R30. This remains independent of heartbeat deployment.

Local test results and artifact identity: [validation](peer-heartbeats-validation.md).

## Rollback and deployment

Revert this change and rebuild to return to probe-only behavior. Keep the newer
decoder for old/new archived logs. Uploads and dry-run acceptance are manual;
local tests and a PR do not deploy a program or establish server behavior.
