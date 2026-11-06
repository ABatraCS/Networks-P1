# Simplified UDP catch-up pair, format v2

Removed heartbeat records/requirements and the five-second total gate.
Baseline N >= 10, five ordered cycles and existing five-way hashmap are unchanged.
A timer/read gap creates unknown samples, including the accumulated interval on
resumption; only windows touching unknown samples are excluded. Counter resets,
changed identities, invalid records and >16 matching profiles still reject.

Validation: 182/182 simulation outcomes, 49/49 actual-WASM boundary/integrity
checks, 6/6 independent ingress audits, 9/9 native tests, 7/7 release detector-only
tests. Four positive trace audits compare 156 known source-seconds exactly;
two negatives have no emitted profiles to compare. Timer boundaries are derived
from config-pipe latency plus the 72-byte command's serialization time.

Typical positive log: 164 bytes. Typical negative: empty. Maximum: 2,624 bytes.
Tests include unknown samples outside/inside matches and shapes that pass the
individual phase bounds but fail the removed cycle-total bounds.

This changes both binary formats: use the updated logger and detector together.
Timing-shift and hash-collision limitations remain. No hidden-grader win is
established. These are pre-submission local results; the user subsequently
reported the claim did not work, but the server reply is not recorded locally.

Hashes: see SHA256SUMS. Test details: SIMULATIONS.json, AUDIT.json, LOG-TESTS.json.
