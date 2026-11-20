# Handoff: build the Round 4 switch with signed transit buyers

For Arnav. Written 2026-11-19 about 20:55 CT (02:55Z). The Round 4 cutoff is
**22:00 CT (04:00Z)**, and the upload needs a passing dry run before then.

## What this is

We are offering other teams transit at $0.85/Mb (files in `submission/sell/`).
A team that signs is billed on every Mb between us, but today's switch gives
it nothing new: a team with a peer file as well as a transit file is labelled
"peer", so it gets no customer routes.

The branch **`switch-signed-buyers`** (commit `f80c183`, on the remote) fixes
that. You list the signed transit files, rebuild, and the switch treats those
teams as customers.

It has not been merged into `p4-main` and nobody but the agent that wrote it
has reviewed the code.

## If you run out of time

Do nothing. With no upload, the switch already on the website runs Round 4.
Signed buyers are then billed without getting routes this round, which is the
risk the team accepted when sending the files tonight.

## Steps (about 40 minutes if nothing goes wrong)

1. **Get the branch** (5 min).
   ```sh
   git fetch origin
   git checkout switch-signed-buyers
   git merge origin/p4-main
   ```
   The branch is a few commits behind `p4-main`. The switch sources do not
   overlap; the only likely conflict is `a4-notes/round-decisions.md` (keep
   both sides).

2. **List what is signed** (10 min). On the website's Agreements page, find
   each of our transit files that is signed by both sides and in term for
   Round 4. Add one line per file to `examples/a4_switch/signed.txt`, using
   the sell-file name, with the agreement number as a comment:
   ```
   w2_network_transit        # #1301, read 21:05 CT
   ```
   The file's header explains the second line form (for a transit agreement
   that is not one of our sell files). If nothing is signed, leave the list
   empty: the switch then behaves exactly as the current one.

3. **Check three numbers in `examples/a4_switch/src/policy_rules.rs`,
   `PAID_PROVIDERS`** (5 min). A provider's routes go to a buyer only if the
   buyer's price is at or above our cost, so these must be right.
   - World 1, Network Champions (AS27): set to $0.80. Two files were open,
     #1233 at $0.70 and #1139 at $0.80. Use whichever is signed; if neither
     is, delete the row.
   - World 2, 123455 (AS19): $0.85, from the renewing file #434. Confirm it
     renewed at that price.
   - World 2, GPT 1 (AS1): a commented-out row for #1273 at $0.65. Uncomment
     only if #1273 is signed.
   RedBull (AS14, World 2) is marked never-resold. Leave it.

4. **Worlds 3 and 4** (5 min, only if you list a buyer there). We are AS13 in
   both worlds and the switch cannot tell them apart, so a World 4 buyer
   listed as AS n is also treated as a buyer in World 3, where AS n is a
   different team. The build fails until you either list that other team too
   or add a `shared-seat-ok` line. Add `shared-seat-ok` only after checking
   we hold no agreement with the other team; otherwise it gets our routes
   free. When in doubt, leave World 3 and World 4 buyers off the list.

5. **Old Rapid Otters rules** (2 min). `PEER_SWAP_EXPORTS` in the same file
   still has two World 4 entries marked "ROUND 3 ONLY: delete before the
   Round 4 cutoff unless a transit file with Rapid Otters is in force".
   Check on the website and delete them if no such file is in force.

6. **Build and test** (10 min).
   ```sh
   make test          # 154 tests; all should pass
   make program       # writes submission/switch.wasm
   make test-realistic
   ```
   `make test-realistic` stops at one known failure,
   `a4_diary_volume::sampled_delivery_and_volume_agree_with_the_simulators_meter`.
   It fails the same way on the old switch. Anything else failing is new.
   A misspelled name in `signed.txt` fails the build with a message naming it.

7. **Upload** (5 min plus the dry run). A person uploads
   `submission/switch.wasm` on the website and waits for the dry run to pass.
   Then add a row to `a4-notes/round-decisions.md` with the sha256 of the
   file, the lines in `signed.txt` and the dry-run result, and push.

## What has and has not been checked

- With an empty list, the new policy gave the same answer as the old one on
  more than 25,000 routing questions.
- In the kit, a buyer labelled "peer" with a transit file sent 74 packets
  through us and got 66 back, and paid; an unsigned peer got none through.
- The price test and the resale of 123455's routes are covered by unit tests
  only, not by a simulator run.
- No agent has seen which sell files were uploaded or signed tonight.

## Known limits

- A World 2 buyer does not get a far destination where RedBull offers a route
  of the same length as 123455's: our switch picks RedBull's, and RedBull's
  routes are never passed on.
- The price in the list comes from `submission/sell/README.md` ($0.85), not
  from the signed agreement. If someone signed at another price, use the
  explicit line form.
- The buyer's $600 cap is not visible to the switch.

## Where things are

| What | Where |
|---|---|
| Signed list | `examples/a4_switch/signed.txt` |
| Provider costs and flags | `examples/a4_switch/src/policy_rules.rs` |
| Policy | `examples/a4_switch/src/policy.rs` |
| How the list becomes tables | `examples/a4_switch/build.rs`, `src/signed_list.rs` |
| Tests | `examples/a4_switch/src/signed_tests.rs`, `tests/a4_signed_buyers.rs` |
| Longer write-up | `examples/a4_switch/README.md`, "Signed transit buyers" |
| The files we sent | `submission/sell/README.md` |
