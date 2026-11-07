# Claim: many-to-one UDP flood at S7 (Egg 11, Traffic)

Copies the rule another team won Egg 11 (DDoS) with. **Won as claim 17
(Nov 7, 2026): Egg 11 · Traffic · Cloudflare DDoS.** The reply is in
`RESULT.txt`.

**Rule.** Some destination bucket (low 4 bits of the destination address)
gets at least 600 UDP packets/s from at least 8 source slots (low 4 bits
of the source address), for 6 consecutive seconds. Every logged second
must pass, and at most one second may be unlogged. The counts are taken
at S7's host-port egress. Design and [user]/[claude] choices:
[examples/ddos_fanin/README.md](../../../examples/ddos_fanin/README.md).

**Truth.** Runs 1-2: about 155 Home users hosts at S2 (all 16 slots,
inferred: no truth log counts senders) send 2,000 and 2,500 pkt/s of
64 B UDP for 15 s to an S7 host the logger couldn't name. It is not
Fastly's server; the egg's name points to Cloudflare.

## Files

- `switch.wasm`, `detect.wasm`: the pair to upload. Checksums are in
  `SHA256SUMS`.
- `COMMIT`: the commit both were built from. A rebuild from the repo's
  checkout matches `SHA256SUMS`. The switch build embeds the absolute
  path of `switch_program_types`, so a checkout elsewhere gives a
  different `switch.wasm` hash with the same code.
- `RESULTS.txt`: the practice-check table, the per-run trace audit, and
  the crash check.

## Validation (local only)

- **Worlds:** `worlds/ddos-fanin`, 20 worlds x loads 1.0/1.25/1.5:
  **60 of 60 right**.
- **Trace audit:** the log matched the simulator trace ledger exactly in
  60 of 60 runs.
- **Log size:** at most 1,052 B (cap 24,576 B).
- **Crash check:** practice truth runs a/b/c on the grid at 3 loads: 9 of
  9 exit 0. The truth-like world at load 1.5 (busy S7) also ran clean.
- **Unit tests:** 21 (switch build) and 14 (detector build) pass.
- **Reproduce:** `make check-ddos-fanin`.

## Risks

- The thresholds are copied, not fitted. The 8-slot boundary is tested
  at exactly 8 (yes) and 7 (no).
- If the hidden flood targets a host off S7, this sees nothing.
- No truth log carries this record format, so there is no replay on
  `submissions/run*/team.log`.
