# Heartbeat validation — 2026-11-17

Local validation only; no website submission or game API requests. Implementation
and residual trust limits: [peer-heartbeats.md](peer-heartbeats.md).

Candidate: default release build with `A4_BUILD=1117400`, 319,840 bytes,
SHA-256 `e1dc4579358daf6954bc8bb9048d0b6da8d23d3a7d1d72db2370efd36aa3da82`.
A build tag is a label; use the hash to identify the binary.

- 142 default switch unit tests passed, including two-arrival enrollment,
  exact 400 ms boundary, missing/invalid admission receipts, no live helper,
  ordinary timeout, both recovery arrival orders, pre-budget versus admitted
  send accounting, control reserves and evidence-budget exhaustion.
- 141 experimental fairness unit tests passed. That feature retains its
  previous behavior without heartbeat support because it uses all eight stages.
- 24 actual-WASM integration tests passed across `a4_probe_guard`,
  `a4_sample_pipeline`, `a4_border_stress`, `a4_failures_realistic`, and
  `a4_diary_volume`. These include pre-punt flood/rearm, TinyVM validation,
  inherited metadata isolation, high-degree helper sweeps, physical outage
  withdrawal and recovery, and live heartbeat enrollment. At 600 ms after the
  peer outage the participating peer has switched exits; the starter peer still
  uses the ordinary timeout.
- All 107 replay/diary library and integration tests passed, including legacy
  downloaded fixtures, new escaped v7 fields and separate stop scopes, and
  practice replay reconciliation. The worktree needed local simulator/WASM
  build artifacts before the full replay tests could run.
- The offline report test passed: separate rounds/directions, provenance hashes,
  official settlement amounts, logging limits, unknown causal dollars, and
  rejection of mismatched AS/duplicate round inputs.
- The 30-second stress run stayed under 65,536 raw bytes per AS. Peer evidence
  continued through 29 seconds after ordinary periodic logging stopped; no
  evidence omitted during the normal ten-second practice interval.

The old diary comparison mixed partial snapshots with 30 seconds of meters and
compared reply snapshots newer than helper-send snapshots. Tests now compare
complete common sampling intervals and align reply times with helper evidence.
On-time confidence checks require adequate trace coverage: sparse returned
traces, particularly slow Tier-1 Calls, cannot support an unbiased on-time
fraction. The original conservative aggregate volume bound is retained. This
changes validation of evidence, not forwarding or sampling.

Reproduce (build fixture programs with `make practice-programs` first):

```sh
A4_BUILD=1117400 make program
make test
A4_TEST_PROGRAM="$PWD/submission/switch.wasm" \
A4_SWITCH_WASM="$PWD/submission/switch.wasm" \
cargo test --offline --locked --release \
  --test a4_probe_guard --test a4_sample_pipeline --test a4_border_stress \
  --test a4_failures_realistic --test a4_diary_volume
cargo test --offline --locked --manifest-path tools/a4_replay/Cargo.toml --lib --tests
python3 -m unittest tools.peer_health.test_report
```

These are deterministic local simulations, not live results, an exact replay of
a past round, proof against forged trace replies, or a causal historical loss
estimate. A person must upload the exact desired WASM and inspect the website's
dry run. No automatic financial punishment or cross-round routing changes are
included. Rollback is a revert and rebuild of the switch; the decoder remains
backward compatible.

Eight offline scenarios were each run with the pre-change switch at `43b5b98`
and the candidate (16 successful simulations; no stopped programs or policy /
settlement failures). Other teams use the supplied starter, except the backup
seller is held on the candidate in both variants as in `practice.py`.

| Scenario | Baseline utility | Candidate utility |
|---|---:|---:|
| Practice, Tier-1, healthy | $480.54 | $480.54 |
| Practice, Tier-1, landslide | $326.01 | $326.01 |
| Full, Tier-1, healthy | $481.09 | $481.09 |
| Full, Tier-1, landslide | $326.07 | $326.07 |
| Practice, peers, healthy | $1,741.09 | $1,741.09 |
| Practice, peers, landslide | $1,523.31 | $1,523.23 |
| Practice, backup, landslide | $896.56 | $896.56 |
| Full, microwave, healthy | $1,142.62 | $1,142.62 |

This suite checks regression cost, not the gain against a cooperating peer;
cooperating-peer accelerated failover is covered by the actual-WASM outage test.
