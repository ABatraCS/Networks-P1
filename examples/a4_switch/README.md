# A4 default submission

Our A4 submission combines the supplied routing policy with our A2 switch from
[PR #12](https://github.com/ABatraCS/Networks-P1/pull/12). All implementation
modules live in `src/`; the starter and A2 reference remain separate.

```sh
make program         # submission/switch.wasm
make test            # native A4 and original A2 tests
make test-realistic  # actual WASM: peers, transit, outages, budgets, hardware
make practice        # 16 runs across eight scenarios against starter
make queue-bench     # mixed peers / demand sweep; see queue_bench.md
make test-fairness   # separate experimental build, native and actual-VM tests
```

Upload `submission/switch.wasm` manually and check the website's dry run.
No website actions are automated. Local `rules.json` remains provisional.

## Integrated behavior

| Feature | Implementation |
|---|---|
| Peering / ordinary transit | `policy.rs`: customer > peer > provider > Tier-1; usual exports with explicit `policy_rules.rs` exceptions ([decision register](../../a4-notes/routing-policy.md)) |
| Forwarding / backup | `router.rs`: platform-selected prefixes, internal hop distance plus neighbour MED, route diffs and backup routes during partitions |
| Five DRR queues | `queues.rs`: control, Trading, Calls drain each visit; Web / Video split remaining service equally; caps follow hardware byte budget |
| Home bulk at Tier-1 | `home_tier1.rs`: drop recognized own-home Web/Video at a local Tier-1 exit; retain peer, company, transit, incoming, and urgent traffic |
| Internal failures | `control.rs`: known internal links only, hello timeout, sequence-numbered LSA flooding and recovery |
| Border / IXP failures | `border.rs`: one-hop TTL-expiry diagnostics via our internal helpers, internal status flooding, route withdrawal and restoration |
| Injection budget | `budget.rs`: 8,000 B/s with 8,000-byte burst, hello/control reserves and fair admission among probes; route/timer actions always retained |
| Input isolation | `router.rs`: actual-ingress control allowlist, exact probe-egress allowlist, metadata reset and masked probe key |
| Optional prefix fairness | `fairness.rs`, behind `source-fairness`; separate experimental WASM, off in default |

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

DRR weights are not strict preemptive priority. Queue tuning did not justify
changing existing caps/weights; the switch does not beat FIFO in every workload.
See [queue benchmark measurements](queue_bench.md) and
[final validation](VALIDATION.md) for results and artifact identity.

## Outbound home Web/Video at Tier-1

The default submission drops a packet only when its source is a recognized
own-home bulk prefix, its DSCP is Web or Video, its ingress is not a border,
and its selected route leaves this switch directly through Tier-1. Internal
forwarding continues until the final hub makes that exit decision. Peer routes,
company sources, other ASes' sources, Calls, Trading and incoming traffic retain
their normal handling. A peer route withdrawn during a failure falls back to
the guarded Tier-1 default. New route guards are installed before their route
entries, and old guards retired after the old routes are removed.

The motivation uses the local provisional prices: home bulk earns at most
$1/Mb while Tier-1 charges $1.50/Mb. The filter acts before transmission; dropping
incoming traffic after its Tier-1 crossing cannot recover the charge. A4's
independent traffic generators do not stop incoming content when we drop an
outgoing packet. This is an economic policy, not a promise of home connectivity.

**Conservative identity check:** the API has no home/company labels. Enable
filtering only when `info.own` exactly matches the supplied worlds' ten `/24`
prefixes under `10.<AS>.0.0/16`: homes `.1/.2/.3` and `.129/.130/.131` with
Web/Video/Calls respectively; companies `.17/.18/.19/.32` with
Web/Video/Calls/Trading respectively. Only the four home Web/Video prefixes are
filtered. Any extra, missing, duplicate, differently sized or differently
classified prefix disables filtering. The live layout is unverified; an
unfamiliar live layout keeps forwarding. Prefixes are not authenticated, so
this is not an anti-spoofing boundary.

Namespaced entries share the existing class table; the default remains five
stages and the fairness variant eight. The actual-WASM tests in
`tests/a4_home_tier1.rs` check the packet exclusions, peer-route withdrawal,
unknown-layout fallback and classification against role labels for all 48 ASes
across both supplied worlds. These tests establish filtering behavior; they do
not establish a utility improvement in the live worlds.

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
