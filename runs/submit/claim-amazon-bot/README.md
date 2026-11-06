# Amazon bot claim - prepared, not submitted

Prepared 2026-11-05T22:27:21-06:00. No server response, claim number, or egg win is recorded.
Canvas interaction was blocked by the browser connector error
`Cannot read properties of undefined (reading 'timeoutMs')` while creating/selecting a tab.
No upload action was performed.

Upload **switch.wasm** and **detect.wasm** together to **A3 - Claim**.
Check that the previous claim has a reply before uploading another pair.

## Rule

At S7, find a single TCP source that stays active at a stable learned rate
through seconds 1-38, alongside an intermittent population on another local
host port in the same /24. Source addresses, host suffix, packet sizes,
destination, and exact packet rate are not hardcoded. This is a hypothesis
for the Amazon bot, not a confirmed hidden specification.

[Full requirement and evidence tables](REQUIREMENTS.md).
[Source README](../../../examples/amazon_bot/README.md).
[Independent world catalog](../../../worlds/amazon-bot/README.md).
[Fixed-S7 world catalog](../../../worlds/amazon-bot/s7/README.md).

## Validation

- `make check-amazon-bot` completed successfully on the final workspace build.
- 63/63 labeled simulator outcomes, including 48 independent core cases at three loads.
- 18 exploratory results are explicitly unscored.
- 25/25 actual detector WASM boundary/integrity cases.
- Four full-packet audits: all 546 port-seconds and identity/byte metadata agree.
- 6/6 native switch/detector tests and 4/4 detector-only tests.
- Maximum valid log 2,880 bytes; 17 profiles/out-of-range ports reject explicitly.

`VALIDATION.json` and `BUILD-AND-CHECK.txt` preserve the results.
The original randomized-placement worlds remain unchanged; this S7-only
logger is not claimed to pass their portability challenge.

## Provenance

Base tracked commit at packaging: `d9687f2bd06e639cee7c669ebffe38a274a3ce7b`. New implementation files were uncommitted when packaged;
`SOURCE.tar.gz` and `SOURCE_SHA256SUMS` identify their exact contents.
Rust toolchain: rustc 1.98.1 / cargo 1.98.1; release target wasm32-unknown-unknown.
`SHA256SUMS` identifies the exact tested upload files. The broad logger and
prior claim artifacts were not changed. No claim ledger entry is fabricated.
