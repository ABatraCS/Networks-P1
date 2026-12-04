# Shared-cache bids: 50 credits per party

Built November 18, 2026 from the partner groups at `fbb674f`. These are separate escalation versions; the original crates remain unchanged.

| World | IXP | Other parties | Total cr | WASM | Source | Website text preview |
|---|---|---|---:|---|---|---|
| W1 | 2 | Bmobile | 100 | [w1_east_ixp2_50_each.wasm](w1_east_ixp2_50_each.wasm) | [source](w1_east_ixp2_50_each.rs) | [preview](w1_east_ixp2_50_each.wasm.preview.txt) |
| W1 | 1 | 123455, Bmobile | 150 | [w1_west_ixp1_50_each.wasm](w1_west_ixp1_50_each.wasm) | [source](w1_west_ixp1_50_each.rs) | [preview](w1_west_ixp1_50_each.wasm.preview.txt) |
| W2 | 0 | Burst Lanterns, spatulameow, bevo_baddies | 200 | [w2_east_ixp0_50_each.wasm](w2_east_ixp0_50_each.wasm) | [source](w2_east_ixp0_50_each.rs) | [preview](w2_east_ixp0_50_each.wasm.preview.txt) |
| W2 | 7 | Rapid Otters, Burst Lanterns, bevo_baddies | 200 | [w2_west_ixp7_50_each.wasm](w2_west_ixp7_50_each.wasm) | [source](w2_west_ixp7_50_each.rs) | [preview](w2_west_ixp7_50_each.wasm.preview.txt) |
| W3 | 4 | jknetwork, spatulameow | 150 | [w3_east_ixp4_50_each.wasm](w3_east_ixp4_50_each.wasm) | [source](w3_east_ixp4_50_each.rs) | [preview](w3_east_ixp4_50_each.wasm.preview.txt) |
| W3 | 3 | jknetwork | 100 | [w3_west_ixp3_50_each.wasm](w3_west_ixp3_50_each.wasm) | [source](w3_west_ixp3_50_each.rs) | [preview](w3_west_ixp3_50_each.wasm.preview.txt) |
| W4 | 4 | 123455 | 100 | [w4_east_ixp4_50_each.wasm](w4_east_ixp4_50_each.wasm) | [source](w4_east_ixp4_50_each.rs) | [preview](w4_east_ixp4_50_each.wasm.preview.txt) |
| W4 | 3 | Bmobile | 100 | [w4_west_ixp3_50_each.wasm](w4_west_ixp3_50_each.wasm) | [source](w4_west_ixp3_50_each.rs) | [preview](w4_west_ixp3_50_each.wasm.preview.txt) |

JalebiStreet owns every cache. Each party contributes exactly 50 credits. All files have no traffic links, a $0 settlement cap, and a settlement that pays zero. The readable clauses match Arnav's current wording; no service fee has been added.

Validation: all eight compile with `--offline --locked --release --target wasm32-unknown-unknown`; the simulator library parses their embedded deal and executes each WASM for initial and later-round inputs. All return zero payments without traps and preserve supplied state. Embedded parties, world, IXP wording, readable bid amount and individual shares were checked against the manifest and source. SHA-256 hashes are in `manifest.json`. These are local checks, not website acceptance.

Manual use: upload the chosen WASM with its matching `.rs` source. Every participant must sign the new file. Confirm older agreement withdrawal separately; spatulameow's "ok!" does not establish withdrawal or a new signature. If using both IXPs, obtain agreement to both possible wins and account for both credit commitments. Burst Lanterns' no-ongoing-fee condition still stands.

Buildable variant crates: `examples/agreements/shared_cache_50_each/<placement>/`. Example command from repository root:

```sh
cargo build --offline --locked --release --target wasm32-unknown-unknown --target-dir target/shared-cache-50-each --manifest-path examples/agreements/shared_cache_50_each/w2_east_ixp0/Cargo.toml
```
