# UDP catch-up claim — archived pair

Upload **switch.wasm** and **detect.wasm** together to A3 — Claim.
These are the validated format-v2 pair: no heartbeats, no five-second total gate;
N >= 10, five consecutive ordered cycles, and the original five-way hashmap.

182/182 simulated outcomes, 49/49 WASM boundary/integrity checks, six trace audits,
nine native tests and seven release detector-only tests passed. Maximum log:
2,624 bytes. See REPORT.md and the JSON results for scope and known limitations.

SHA256SUMS identifies the two upload files. SOURCE.tar.gz and SOURCE_SHA256SUMS
capture the actual working sources and validation helpers. BASE_COMMIT is only
the checkout base: the new candidate was not committed at packaging time.
The public practice world fixtures are included for reproduction.

The user reports the claim did not work. The server reply, upload identity and
claim number have not been recorded locally; no hidden egg ID is assigned.
The source archive preserves the pre-submission snapshot. After the real reply,
update submissions/SUBMITTED.md and
submissions/EGGS_LEFT.md together, following AGENTS.md.
