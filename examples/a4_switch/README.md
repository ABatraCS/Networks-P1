# A4 default submission

Our A4 submission combines the supplied routing policy with our A2 switch from
[PR #12](https://github.com/ABatraCS/Networks-P1/pull/12). All implementation
modules live in `src/`; the starter remains separate. The original A2 reference
is archived under `obsolete/examples/our_switch/` and is not part of `make test`.

```sh
make program         # submission/switch.wasm
make test            # native A4 tests
make test-realistic  # actual WASM: peers, transit, outages, budgets, hardware
make practice        # 16 runs across eight scenarios against starter
make queue-bench     # mixed peers / demand sweep; see queue_bench.md
make test-fairness   # separate experimental build, native and actual-VM tests
```

Upload `submission/switch.wasm` manually and check the website's dry run.
No website actions are automated. Local `rules.json` has `provisional: false`; this does not verify later course updates.

## Integrated behavior

| Feature | Implementation |
|---|---|
| Peering / ordinary transit | `policy.rs`: customer > peer > provider > Tier-1; usual exports with explicit `policy_rules.rs` exceptions ([decision register](../../a4-notes/routing-policy.md)) |
| Signed transit buyers | `signed.txt` -> `build.rs` -> `policy_rules::SIGNED`: a listed buyer is a customer whatever its label, within a price-versus-cost test against `PAID_PROVIDERS`; see below |
| W1 route swap with AS10 | `policy_rules.rs` `PEER_SWAP_EXPORTS`: as AS5, give peer AS10 our direct peer routes to sector 0 (ASes 1-4), and (proposed, separately removable) give sector-0 peers our direct route to AS10; see below |
| Forwarding / backup | `router.rs`: platform-selected prefixes, internal hop distance plus neighbour MED (`exit_rank` in `lib.rs`; ties go to the lower MED, see below), route diffs and backup routes during partitions |
| Five DRR queues | `queues.rs`: control, Trading, Calls drain each visit; Web / Video split remaining service equally; caps start on the static split and a per-port `QueueSizer` moves packet slots toward the queue whose drops cost most, always within the port's byte budget |
| Internal failures | `control.rs`: known internal links only, hello timeout, sequence-numbered LSA flooding and recovery |
| Border / IXP failures | `border.rs`: one-hop TTL-expiry diagnostics via our internal helpers, internal status flooding, route withdrawal and restoration |
| Injection budget | `budget.rs`: 8,000 B/s with 8,000-byte burst, hello/control reserves and fair admission among probes; route/timer actions always retained |
| Input isolation | `router.rs`: actual-ingress control allowlist, exact probe-egress allowlist, metadata reset and masked probe key |
| Trace sampling | `sampler.rs` rotates the sampled class; the fourth pipeline stage marks every packet of that class entering at a border or host port, so the diary's delivery records stay on without a fifth stage (a fifth stage cost about $30 a run in timing-jittered practice runs) |
| Tier-1 drop | `tier1.rs`: a packet whose route leaves through the Tier-1 is dropped at the first of our switches that sees it, for the classes in `A4_TIER1_DROP` (default Web, Video and Trading, which lose money there; Calls are kept, since at real Tier-1 rates some arrive within their 80 ms target, though none do on the 1/10-scale practice world; `all` drops every class). Route entries for the Tier-1's prefix carry a flag in their id; the fourth stage drops flagged packets of those classes after the trace mark, so sampled drops show in the diary's drop causes. Diary record 21 logs the classes. Covers transit and our own two towns when a peer link or the crossing fails. Not in the fairness build |
| Shared-cache gate | `cache_access.txt` -> `build.rs` -> `cache_gate.rs`: our cache's packets (source `10.<us>.64.0/18`) to a partner marked `block` are dropped at the first of our switches; see below. Not in the fairness build |
| W1 microwave queueing | `microwave.rs`: on AS5's link across the ring only (hub 52 and far switch 55 ports facing it), a full link is shared per far customer (`Equal`) or by price (`Price`); Calls, Trading and our own Web/Video stay first. One-line switch `DEFAULT_MODE` (`Price` from Round 8; `A4_MW_QUEUEING=off|equal` for a variant build). No stage added; other switches and worlds byte-identical. Measured with `microwave_bench.py` |
| Optional prefix fairness | `fairness.rs`, behind `source-fairness`; separate experimental WASM, off in default |

[user] Exit ties go to the lower MED. `exit_rank` is still internal hops
plus neighbour MED, but on a tie the exit nearer the destination (lower MED)
wins instead of the lower switch id. Address blocks sit on hubs, so MED is
0 or 1 and a seller's two exits often tie (0+1 vs 1+0); the old switch-id
tie-break sent half of a backup buyer's traffic straight back to the town it
came from, where it bounced and arrived late. Side effect: on a tie, sector-peer
traffic now crosses our crossing rather than leave at the near IXP. Measurements:
[backup-transit.md section 4](../../a4-notes/backup-transit.md).

Normal-degree switches send hellos every 50 ms, declare silence beyond 200 ms
failed, and refresh LSAs every 500 ms. High-degree hardware slows hello and
refresh cadence, with matching timeouts, to fit the injection budget. Local
changes still trigger immediate advertisements. Budget exhaustion can defer
propagation until a later refresh; convergence is not instantaneous.

Border diagnostics require no cooperation from a peer's program. Another own
switch sends a small probe to our border switch; an allowlisted pipeline action
marks the trace and sends it with TTL zero. It expires at the adjacent foreign
switch **before its pipeline executes**. The reply confirms physical adjacency,
not the peer's willingness to forward customer traffic. Only the one-hop shape
is consumed; probes do not explore foreign internal paths. Tier-1 and links
without platform-advertised routes are excluded. The default pipeline stays
within five stages, including customer-packet sampling.

Normal border timeout is 750 ms; large probe sets get longer sweep-aware
timeouts. Without a live internal helper, absence of replies is unknown rather
than a new failure. Already-known remote failures remain conservative until a
fresh status arrives. A blackholing peer can remain physically live. Routes
remain limited to the platform's pre-round selection: this is not live BGP
renegotiation or discovery of arbitrary alternative AS paths.

Ordinary transit needs signed agreements and matching settlement terms. Backup
also needs a seller that actually forwards between the buyer's towns; signing
an agreement does not give the unmodified starter that behavior. Transit tests
check forwarding paths and bills, including paying a provider that drops traffic.

DRR weights are not strict preemptive priority. The weights are unchanged; the
caps now move at runtime. Every 50 ms timer the sizer reads each port's
per-queue drops, gives the spare slot (if any) to the queue whose drops cost
most at once, and shrinks donor queues by one slot each, handing those slots
over on the next timer so the shrunk queue has drained. Web and Video never
take the Calls and Trading reserve; a queue whose drops do not fall after two
grows stops asking; a port quiet for ten timers walks back to the static split.
The caps never sum past `queue_bytes / 1000`, even though the local simulator
does not enforce the per-port limit. Across 54 practice runs (three seeds; 1x,
1.5x and 2x load; with and without the landslide; the practice world, with
peering, and with peering plus the buffer upgrade) it gained about $3 a run
over the static split: about +$6 a run on the plain practice world (14 runs
better, 3 worse), roughly even with peering or the upgrade. The switch does not beat
FIFO in every workload.
See [queue benchmark measurements](queue_bench.md) and
[final validation](VALIDATION.md) for results and artifact identity.

## W1 route swap with AS10

- [user] The deal: in W1 we (AS5) and AS10 (LAN Lords) swap routes under the
  ordinary paid-peering template (label "peer"). We announce our sector-0
  peer routes to AS10 and carry its traffic for them.
- [claude] Encoded as two entries in `PEER_SWAP_EXPORTS`, matched on our AS
  number (AS5 is our seat only in W1; policy calls carry no world ID).
  W1-EXPORT-001 (forward, agreed) exports a route to AS 1-4 to AS10;
  W1-EXPORT-002 (return, proposed, not confirmed) exports the route to AS10
  to sector-0 peers. Delete the W1-EXPORT-002 entry, and the tests marked
  with it, if AS10 declines.
- [claude] Both rules fire only when the route was learned directly from
  the destination (`as_path == [dest]`) and both the route and the
  neighbour we announce to are peers. Routes AS10 gives us for third
  parties (e.g. sector 3) are never passed on; Tier-1 and provider routes
  never leave; customers keep the usual rule. Local-only entries in
  `PAID_PROVIDERS` are checked first and keep precedence.
- [claude] `rank` is unchanged: its first sort key is "is the Tier-1", so
  any peer route, including `[10, 13]`, beats the Tier-1.

Unit tests in `src/tests.rs` (`w1_route_swap_*`) and the actual-WASM test
`w1_route_swap_carries_as10_and_sector_0_through_our_crossing` in
`tests/a4_transit_realistic.rs` (practice world, which has W1's seat layout)
check the exports, settled routes and delivered AS paths `[10, 5, 3]` and
`[3, 5, 10]`. The [decision register](../../a4-notes/routing-policy.md) records the source
behavior and keeps the proposed return direction distinct from confirmed terms.

## Signed transit buyers (`signed.txt`)

For refund-bearing transit purchases, run `python3 tools/sync_sales.py` before
the final build (or pass `--state FILE` for a saved course API snapshot).
The same read refreshes the sales list, the cache gate including bundled cache
access, and the table included by the WASM routing policy. Run `make test`
and `make program` after refreshing. A later agreement change needs another
refresh and build.

For each destination, `rank` checks the paths the platform actually offers.
When one is an identifiable signed refund buy, it keeps customers and free
peers ahead of paid transit and compares reviewed provider rates assuming
successful delivery above the allowance. World 3 and World 4 share our AS
number, so a refund buy also has to match a distinguishable relationship.
The policy cannot read round-to-date charges, packet class or delivery
traces during route selection. Packet samples collected later can diagnose
loss, but cannot change which transit provider announced the selected route.

A person lists the transit agreements the website shows signed by both sides
in [`signed.txt`](signed.txt): a sell-file name (`w2_network_transit`, at its
README price) or `transit w2 AS25 $0.50/Mb` for any other one. `build.rs`
resolves each line through the tracked `submission/sell/README.md` and writes
`policy_rules::SIGNED`; any mistake (unknown or misspelled name, peer or
cache-access file, two lines for one buyer, the W3/W4 seat clash below) fails
`make program` and `make test`. Empty, the switch decides every policy question
as before (unit grid test, plus an actual-WASM comparison with the base build
in `tests/a4_signed_buyers.rs` when `A4_BASE_WASM` is set).

- [user] The platform labels a team holding both a peer file and a transit file
  with us "peer" (Round 3 logs), while the transit file bills every Mb, either
  way, every class. Our transit files tell buyers we announce the routes of
  every network we hold an agreement with in that world except RedBull.
- [claude] So a listed buyer is a customer whatever its label: it ranks as a
  customer (traffic to it earns its price), it hears our own, customers',
  buyers' and peers' routes, and its routes go to our peers and customers.
  `a_buyer_gets_every_network_its_transit_file_names` checks every name in
  every transit file's list.
- [user] Never advertise transit that would lose money; equal is fine. Each
  paid provider has a cost in `PAID_PROVIDERS` (millionths of a dollar per Mb):
  W2 123455 (AS19) $0.85, W2 RedBull (AS14) $0.85, W1 Network Champions (AS27)
  $0.80 (assumed, #1139; #1233 would be $0.70), and a commented, ready row for
  W2 GPT 1 (AS1) $0.65 (#1273). A provider's routes go to a buyer, and a buyer's
  routes to a provider, only if the buyer's price is at least that cost.
- [user] RedBull is never resold, at any price (`never_resold`; its microwave
  link is full with our own traffic). Set it to `false` to let the price test
  decide.
- [claude] A provider with no row has no known cost, so neither direction is
  announced for buyers (ordinary customers keep the usual rule). Listing a
  customer-labelled buyer can therefore remove routes it had before, from any
  provider without a row.
- [claude] A route is never announced back to the neighbour it came from or
  into a path that already holds the recipient. The platform already skips
  those calls (`src/a4/mod.rs`, `fixed_point`), and the buyer branch refuses
  them as well.
- [claude] World 3 and World 4: our seat is AS13 in both, and the policy input
  has no world id, nor anything else that tells them apart on every call (the
  neighbour sets differ only by AS3 in W3 and AS30 in W4, and those show up
  only in calls about routes through them). So a W3 or W4 transit line for AS n
  applies to whoever is AS n in the other world. The build refuses it unless
  that team is listed too (same price), or the line `shared-seat-ok <name>`
  records that a person checked we hold no peer or transit agreement with that
  other team.
- Limits: `announce` sees only the route we use. If our best route to a
  destination is RedBull's or an unknown-cost provider's, buyers get nothing
  for it, even if a free or resellable route exists (rank breaks equal provider
  routes by path, and AS14 sorts before AS19). Profit is judged against our
  next hop only; the buyer's $600 cap is invisible (Mb past it earn nothing
  while the provider still bills). Cache-access files cannot be listed here: the
  shared-cache gate (`cache_access.txt`, below) decides who gets cache traffic.

## Shared-cache gate (`cache_access.txt`)

Our shared caches send Web and Video from `10.<our AS>.64.0/18` to the homes
of our joint-bid partners. [`cache_access.txt`](cache_access.txt) has one line
per partner, `w2 Burst Lanterns allow`; change the last word to `block`, run
`make test && make program`, and a person uploads `submission/switch.wasm`.

- [user] Cache traffic is gated per partner AS, only for packets from our
  caches; every other packet is untouched.
- [user] `allow` is for a team that has signed our cache-access file OR our
  transit file with us (transit bundles cache access); `block` is for
  everyone else, whose cache packets are dropped because they hold no such
  agreement.
- [user] The shipped file lists every current partner as `allow`, so the
  build forwards exactly as before (same tables; same delivered and dropped
  counts as the p4-main build in `tests/a4_cache_gate.rs`'s world). The
  user flips partners to `block`.
- [claude] A partner with no line is allowed, so nothing changes until
  someone writes `block`. Our own homes are never gated.
- [claude] Team names map to AS numbers through `PARTNERS` in
  `src/cache_access.rs` (W1 123455 AS3, Bmobile AS6; W2 Rapid Otters AS26,
  spatulameow AS3, Burst Lanterns AS31, bevo_baddies AS32; W3 jknetwork
  AS15, spatulameow AS19; W4 Bmobile AS10). A new joint-bid partner needs a
  row there. A typo, a team that is not a partner in that world, a missing
  world, a word other than allow/block or a duplicate line fails the build.
- [claude] W3 and W4 share AS13 and the switch has no world id, so their
  lines merge by AS number. [user] A block whose AS number is an allowed
  cache partner in the other world is relaxed to allow (build warning,
  `relaxed` in the generated table); none is today. Lean to allow.
- [claude] No stage is added. Stage three builds
  `1<<34 | (ip_dst & 0x00FF0000) << 8 | (ip_src & 0x00FFC000)` into m14
  (no shift instruction: eight doublings); stage four looks it up in the
  probe table after the trace mark and the Tier-1 drop. Entries exist only
  for blocked (our AS, their AS) pairs and drop, so a hit can only be our
  cache to a blocked partner, and the entries sit on every switch (no
  reliance on the cache showing up in `own`). Budgets: stage three
  `alu=15` (was 4, used 0), stage four `mem=4` (was 3); 23 and 47
  instructions. Sampled drops show in the diary's drop causes (policy).
- [claude] Diary record 22 (`cache_gate`) lists the blocked ASes once at
  start, and is not written when nothing is blocked. `A4_CACHE_ACCESS=<file>`
  builds from another list (the actual-WASM test uses it).

Tests: `src/cache_gate_tests.rs` (parser, keys, budgets, all-allow tables)
and `tests/a4_cache_gate.rs` (practice world as AS5 with
`try-hardware.py --as 5 shared-cache=3,6`, blocking 123455/AS3).

## Last-minute sync (`tools/sync_sales.py`)

`python3 tools/sync_sales.py` reads the game once through the read-only API
(`harness/tools/na4.py state`; `--state FILE` reads a saved copy, `--dry-run`
writes nothing) and rewrites both lists from what is signed for the next
round. It never acts on the website: a person uploads the switch.

- `cache_access.txt`: each partner's last word becomes `allow` if that team
  has a signed cache-access file or a signed transit sell file (near, full or
  plain) with us in that world, else `block`. Nothing else in the file changes.
- `signed.txt`: the block between `# BEGIN sync_sales` and `# END sync_sales`
  lists each signed transit sell file (near and full both signed: the higher
  price). Hand-written lines outside it are never touched; a buyer that already
  has a hand-written line is left out of the block, with a warning.
- W3/W4 shared seat: the script adds `shared-seat-ok <name>` when the
  other world's team at that AS number holds no signed agreement of any kind
  with us for the round. Otherwise it leaves the buyer OUT, so the build still
  passes, and prints `!!! SHARED SEAT`; to list it anyway, write
  `shared-seat-ok <name>` by hand outside the block and rerun. A W3 and a
  W4 buyer at one AS number at different prices would fail the build, so the
  script leaves them out too, with the same warning.
- "Signed" means status signed, every party signed, and the file covers the
  next round: in term, starting at the next cutoff, or ending the round before
  with no renewal declined (it renews). A state file is one of our sell files
  by its sha256 (`submission/sell/SHA256SUMS`), else by its uploaded file name;
  world and team must match the README row.
- Warnings: transit and cache access both signed (pays twice: cancel one),
  near and full both signed, our offers still open, signed transit we sell
  that is not a sell file, and sell-looking files it cannot match.

At 9:50 PM CT (cutoff 10:00 PM CT):

1. On the website, by hand: withdraw our offers that are still unsigned.
2. `python3 tools/sync_sales.py`, and read every warning.
3. `make test && make program`.
4. A person uploads `submission/switch.wasm` and checks the dry run passes.
5. Fallback: around 9:30, upload an all-allow build (the committed lists) and
   let its dry run pass first, so a late failure leaves that build running.

Tests: `python3 -m unittest tools.test_sync_sales`.

## Experimental source-prefix policing

`make program-fairness` builds `submission/switch-fairness-experimental.wasm`
without overwriting the default. It uses eight stages and seven queues.
Web/Video packets share static per-source-prefix, per-egress byte buckets;
Trading, Calls, control and probes bypass policing. A smaller green allowance
selects an extra weighted queue without changing DSCP.

This is an explicit A4 redesign, not A2's negotiated max-min allocation or a
service guarantee. A4 provides no customer requested-rate contracts. Up to 127
known prefixes plus a shared unknown group divide each supported egress equally;
idle shares are not borrowed. At most 16 nonzero-capacity egress ports are
policed; additional ports bypass it. Prefix identity is not authenticated.
Missing configuration fails open for ordinary policing and loses the green
bonus if only the green line is missing. These choices can waste capacity and
reduce utility. Keep this build experimental unless a measured strategy calls
for those tradeoffs.

The tests exercise actual emitted WASM/TinyVM pipelines, isolated prefix/egress
budgets, burst depletion/refill, urgent bypass, route remapping, and incomplete
configuration. Successful behavior tests establish those semantics, not a
competitive advantage or guaranteed fairness to individual IP addresses.

## Reproducible local evidence

`practice.py` retains statements, worlds and diagnostics under
`target/practice/` inside this example. `queue_bench.py` snapshots the candidate,
fixed peer, baseline and simulator; its summaries include class volumes,
company q, utility and payments. Transit tests retain unique per-run evidence
under the repository's `target/a4-transit-realistic/`.

Tests use supplied FIFO peers, our DRR program, a selective-export provider and
a blackhole provider. They do not imply particular classmates use these
implementations. Local test success is distinct from live upload acceptance.
