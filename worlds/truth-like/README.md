# Truth-like measurement environment

`run1.toml` is an approximation inferred from the first truth log, not the
hidden world. It already contains 53 customer entries, S8's 25 packets/s
unnumbered TCP stream stopping at 18 s, Mapper, fan-out traffic, and the
observed link events. Preserve this baseline when testing hypotheses.

Generate the controlled suite (Python 3, standard library only):

```sh
make truth-suite-generate
```

Build the simulator, dump tool and current truth logger, then run selected cases:

```sh
make truth-suite SUITE_CASES="baseline login-continues cam-wire-loss addresses-2"
make truth-suite SUITE_CASES="report-pressure claim-cap" SUITE_LOAD=1.5
make truth-suite
```

The default output directory is `runs/truth-suite/`; `--output` selects another.
Make overrides are `SUITE_OUT`, `SUITE_LOAD`, `SUITE_CASES`, and `SUITE_TIMEOUT`.
`--program` selects a specific WASM and `--timeout` bounds each subprocess.
Run names include the load; repeat runs at the same load overwrite their outputs.
The JSON audit records world and program hashes. These runs do not submit anything.

## Controlled cases

The generated `manifest.json` describes all 22 cases:

- Baseline with all observed-pattern approximations together.
- S8 continues, stops early, stops in the final second, resumes after two
  seconds, or the stopping stream belongs to the other Login.
- Cam link normal, deeper queue with bottleneck, shallow queue without
  bottleneck, link-wide random loss, or bursty Cam-B at the same nominal mean.
- UDP flood absent, weaker, shorter, or in the final second.
- Reduced report bandwidth and tiny report queues; separate 24 KB log-cap case.
- Two deterministic address permutations and seeds. Whole /24 groups move
  together so split subnets retain their relationships.
- Failure, delay, and capacity plant-family ablations, keeping other plants on.

Repeat with `--load 1.0`, `1.25`, and `1.5` to stress reporting. These are
measurement challenges, not claimed labels for hidden eggs. In particular,
link-wide loss is an alternative to the shallow-queue hypothesis, not evidence
that Cam-B's hidden mechanism is random loss.

## Measurement audit

`simlog_dump TRACE --host-traffic` additionally emits customer data/ACK ingress
at host ports. Ordinary dumps remain unchanged. The suite compares those
simulator observations with reconstructed logger counters per switch/second:

- Log bytes, bytes by record kind, and full decoding.
- Missing reports for every configured switch and all 40 seconds, including
  second 39 and completely absent switches.
- Actual versus logged host-ingress bytes, including unnumbered traffic and ACKs.
- Absolute error on reported windows, separately from bytes in missing windows.
- The 15 largest discrepancies with explicit report-present flags.
- Existing stress checks, saved separately as `.checks.txt`.

Every case saves `.team`, `.simlog`, `.dump`, `.out`, `.audit.json`, and
`.checks.txt`. A measurement failure returns nonzero **after continuing the
remaining selected cases**. A simulator/tool failure stops immediately.
Missing windows during intentional outages are still shown: the audit measures
coverage rather than declaring those absences harmless. Delta rounding can
produce nonzero byte errors; the audit reports exact differences, not a tolerance.

## Fidelity boundaries

- The simulator rejects overlapping customer prefixes. The baseline represents
  real /24 plus special /32 customers as disjoint /25s; this suite preserves that
  approximation. It does not test genuine longest-prefix overlap handling.
- Flood ownership, several peers and camera queue settings are hypotheses.
- S5's outage is represented by cutting its three links, not rebooting its state.
- The audit currently checks aggregate ingress bytes and telemetry coverage;
  it does not establish per-customer delivery, delay accuracy, or detector success.
- Many-source floods, exact background fan-out and rate limiting need additional
  traffic-model support. The generated suite does not pretend to implement them.
