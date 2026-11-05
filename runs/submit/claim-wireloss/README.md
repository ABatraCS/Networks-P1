# Claim 13: egg 16, The leaky link

User-supplied Canvas screenshot confirms one new egg and 88 total points.
The previous total was 72: egg 16 added 16 points and is hard.

These exact binaries match Downloads `switch-wireloss.wasm` and
`detector-wireloss.wasm`, the locally validated pair. The screenshot has no
hashes; attribution to this pair comes from the conversation sequence.
`RESULT.txt` transcribes the reply; `SHA256SUMS` preserves artifact identity.

Source is committed alongside this directory in `examples/wireloss/`.
`BASE_COMMIT` is the checkout base before that source commit, not a claim
that its unmodified tree built these files. `SOURCE.tar.gz` captures the
source files staged for this change, including the isolated Make targets.

Validation: 54 direct-counter simulations at three loads and 20 unit tests
(12 direct-counter/logger tests and 8 legacy tests). The two original truth
logs pass only the explicitly separate legacy byte-based detector; they lack
the new cumulative counters. See `VALIDATION.json` and the source README.
