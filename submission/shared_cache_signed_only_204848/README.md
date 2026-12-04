# Shared-cache backups excluding unsigned partners

Signatures checked via read-only API at **2026-11-18 20:48:48 CT** (`2026-11-19T02:48:48Z`).

Pricing used: **50 credits each, minimum 100 total**. This is the stated interpretation of "100 if less"; it is not a claim that every partner accepted a new amount or file.

| Placement | Retained partners besides JalebiStreet | Removed unsigned partners | Each | Total | WASM | Source | Preview |
|---|---|---|---:|---:|---|---|---|
| W2 IXP0 | spatulameow, bevo_baddies | Burst Lanterns | 50 | 150 | [WASM](w2_east_ixp0_signed_only_50_each.wasm) | [source](w2_east_ixp0_signed_only_50_each.rs) | [text](w2_east_ixp0_signed_only_50_each.wasm.preview.txt) |
| W2 IXP7 | bevo_baddies | Rapid Otters, Burst Lanterns | 50 | 100 | [WASM](w2_west_ixp7_signed_only_50_each.wasm) | [source](w2_west_ixp7_signed_only_50_each.rs) | [text](w2_west_ixp7_signed_only_50_each.wasm.preview.txt) |

Both files retain JalebiStreet ownership and zero settlement payments. All embedded parties, worlds, IXP wording, bid sums and shares were verified, along with actual WASM execution (initial/later inputs, zero payments, preserved state).

Manual next steps: upload the chosen replacement with its matching source, have every retained party sign again, and check the live minimum and credits before the last signature. Old signatures do not transfer. If keeping both IXP bids, confirm consent and capacity for two wins; bevo_baddies is in both. Existing #998/#999 are still open in the snapshot; manage withdrawals by hand as appropriate. No agent uploads, signatures, bids or withdrawals were made.

W4 east #995 still lacked 123455 at that read. Removing them leaves one party: no valid shared-cache agreement can be generated (shared cache is joint-bid-only, at least two parties). W4 west #996 with Bmobile was already fully signed and winning. W1 #990 and W3 #991 were also fully signed and winning; their groups were preserved. Old W2 #993/#994 were withdrawn.

All live status claims above use the stated snapshot; a person must recheck before acting.
