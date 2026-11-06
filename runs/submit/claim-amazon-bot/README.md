# Amazon bot claim - prepared, not submitted

Prepared 2026-11-05T22:45:19-06:00. No server response, claim number, or egg win is recorded.
Canvas interaction was blocked by the browser connector error
`Cannot read properties of undefined (reading 'timeoutMs')` while creating/selecting a tab.
No upload action was performed.

Upload **switch.wasm** and **detect.wasm** together to **A3 - Claim**.
Check that the previous claim has a reply before uploading another pair.

**Known regression:** 12/12 rejects the reconstructed 4-on/12-off positive
model at all three loads (only 11 active shopper seconds). Validation is
60/63 and the check command exits nonzero; labels were not changed.

## Rule

At S7, find a single TCP source active and near its learned median in at least
36 consecutive seconds within the 38-second post-startup capture, alongside an intermittent population on another local
host port in the same /24. Shoppers must total >=12 active (>=5 TCP packets)
and >=12 silent (zero TCP packets) seconds; the >=4-second silent-run rule remains. The rate band is now ±5% of the median
(45–49 packets/s at median 47), with no two-packet minimum tolerance. Source addresses, host suffix, packet sizes,
destination, and exact packet rate are not hardcoded. This is a hypothesis
for the Amazon bot, not a confirmed hidden specification. Every second within the qualifying 36-second window must pass. Only seconds
outside it may be silent or outside the band; unknown measurements reject.

[Full requirement and evidence tables](REQUIREMENTS.md).
[Source README](../../../examples/amazon_bot/README.md).
[Independent world catalog](../../../worlds/amazon-bot/README.md).
[Fixed-S7 world catalog](../../../worlds/amazon-bot/s7/README.md).

## Validation

- `make check-amazon-bot` completed with three expected-YES mismatches on the reconstructed 4-on/12-off model.
- 60/63 labeled simulator outcomes, including 48 independent core cases at three loads.
- 18 exploratory results are explicitly unscored.
- 48/48 actual detector WASM boundary/integrity cases.
- Four full-packet audits: all 546 port-seconds and identity/byte metadata agree.
- 6/6 native switch/detector tests and 4/4 detector-only tests.
- Maximum valid log 2,880 bytes; 17 profiles/out-of-range ports reject explicitly.

`VALIDATION.json` and `BUILD-AND-CHECK.txt` preserve the results.
The original randomized-placement worlds remain unchanged; this S7-only
logger is not claimed to pass their portability challenge.

## Provenance

Base tracked commit at packaging: `a2bbf16c29f9c26a9e9487b30222d32f38319cd4`. The tolerance, 36-second, and 12/12 shopper revisions were uncommitted when packaged;
`SOURCE.tar.gz` and `SOURCE_SHA256SUMS` identify their exact contents.
Rust toolchain: rustc 1.98.1 / cargo 1.98.1; release target wasm32-unknown-unknown.
`SHA256SUMS` identifies the exact tested upload files. The broad logger and
prior claim artifacts were not changed. No claim ledger entry is fabricated.

The previous ±25% package is preserved in Git commit `a2bbf16`.
