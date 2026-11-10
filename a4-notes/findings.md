# A4 findings

Attribution: **Karmanyaah Malhotra**, line by line as requested. These notes
capture the findings and strategy questions from our discussion. Timestamps
are approximate **note-entry times in Central Time**, not reconstructed times
of individual chat messages. Numerical claims describe the local kit;
`rules.json` remains marked provisional, and the live website's frozen values
have not been verified. Proposed strategies below have not been implemented.

## 2026-11-09 ~23:30 CT — Route advertisements

- **Karmanyaah Malhotra:** Agreements enable inter-AS route exchange; our WASM policy decides which offered route to select (`rank`) and which neighbours hear about it (`announce`). The simulator computes those routes before the round. [API](../docs/a4-api-guide.md)
- **Karmanyaah Malhotra:** Our current policy advertises our own destinations and customer-learned routes to peers/providers; transit customers hear all selected routes except Tier-1 routes, which the platform never exports. Here, a customer means another AS buying transit from us. [Policy](../examples/a4_starter/src/policy.rs)
- **Karmanyaah Malhotra:** Peering with B does not automatically provide transit to B's peer C. The usual export policy does not pass peer-learned routes to another peer. [Policy](../examples/a4_starter/src/policy.rs)
- **Karmanyaah Malhotra:** Our route preference is customer, peer, provider, then Tier-1; ties favour shorter AS paths. During the round, forwarding chooses among the selected neighbour's exits and reacts to internal failures. [Switch](../examples/a4_switch/src/lib.rs)

## 2026-11-09 ~23:30 CT — Packet tags and scoring

- **Karmanyaah Malhotra:** Traffic classes are tagged in IP DSCP: Web=1, Video=2, Calls=3, Trading=4. Packets do not carry the routing policy's AS path or a peer/customer/provider relationship tag. [API](../docs/a4-api-guide.md)
- **Karmanyaah Malhotra:** TinyVM can rewrite DSCP with `StoreField`. We can instead change our local class-to-queue mapping without altering the packet's class tag. [Packet fields](../src/packet.rs), [queues](../examples/a4_switch/src/queues.rs)
- **Karmanyaah Malhotra:** Home revenue and company delivery fractions use the source app's configured class and deadline, not the rewritten DSCP. Retagging Calls as Video does not turn a late Call into an on-time customer delivery. [Scoring](../src/a4/mod.rs)
- **Karmanyaah Malhotra:** Settlement meters use the packet's final DSCP and its deadline for all recorded border crossings. A Call delivered at 100 ms but retagged Video can be late for customer scoring yet on time in settlement readings. This is a local-kit accounting inconsistency; live-grader behaviour is unverified. [Meter](../src/a4/meter.rs)

## 2026-11-09 ~23:30 CT — Packet generation and buffering

- **Karmanyaah Malhotra:** A timer callback can batch many injection actions. WASM execution consumes fuel and wall-clock runtime but does not itself advance simulation time; returned actions traverse the config pipe. Practice defaults are 10 microseconds of latency plus serialization at 1 Gb/s. [Dispatch](../src/sim.rs), [pipe defaults](../src/switch.rs)
- **Karmanyaah Malhotra:** A4 limits injection to 10,000 bytes/second per switch with a 10,000-byte burst bucket. Excess injections are dropped immediately, not deferred; our hellos and LSAs share this allowance. [Rules](../rules.json), [dispatch](../src/sim.rs)
- **Karmanyaah Malhotra:** A controller can hold a software backlog, but waiting does not accumulate more than 10 KB of injection credit. Base WASM memory is 128 MiB and a callback's encoded output is capped at 1 MiB. [Rules](../rules.json)
- **Karmanyaah Malhotra:** Punt-and-reinject is not transparent buffering of customer traffic: there is no resume-original-packet action, and reinjection creates a controller-originated packet without the original customer's delivery history. Use egress queues to buffer original traffic. [Injection](../src/wasm.rs), [actions](../src/controller.rs)

## 2026-11-09 ~23:30 CT — Demand and prices

- **Karmanyaah Malhotra:** Web: 200 ms deadline, $1 per on-time home Mb, $200 Amazon contract per sector/round. Average unique generated demand allocated per AS is 33 Mbps: 6 company + 18 outbound inter-sector home + 9 external. [Rules](../rules.json)
- **Karmanyaah Malhotra:** Video: 400 ms deadline, $1 per on-time home Mb, $600 Netflix contract per sector/round. Average unique generated demand allocated per AS is 84 Mbps: 21 company + 42 outbound inter-sector home + 21 external. [Rules](../rules.json)
- **Karmanyaah Malhotra:** Calls: 80 ms deadline, $35 per on-time home Mb, $1,600 Zoom contract per sector/round. Demand is 1.5 Mbps company-to-home plus 1.5 Mbps home-to-company per AS. Trading: 30 ms, no home revenue, $800 Jane Street contract per sector/round, 1.4 Mbps originating per AS. These are real rates; practice scales rates to one tenth and rescales money. [Rules](../rules.json)
- **Karmanyaah Malhotra:** Company Web/Video traffic goes to homes in the same sector; additional Web/Video traffic goes home-to-home across sectors and from external content to homes. Calls run both ways between Zoom and homes. Trading runs between Jane Street sites in different sectors. These generated demand totals count each packet once, not both endpoints or every transit hop. [Rules](../rules.json)

## 2026-11-09 ~23:30 CT — Revenue incentives

- **Karmanyaah Malhotra:** Company contracts are fixed pools divided among the sector's four ASes in proportion to their on-time fractions squared: `contract * q_ours^2 / sum(q_i^2)`. Equal performance gives each 25%; if all fractions are zero, the local implementation also splits equally. [Scoring](../src/a4/mod.rs)
- **Karmanyaah Malhotra:** Home revenue is not a fixed pool: every additional on-time Mb can earn more. Delivering faster within the same deadline earns nothing extra; reducing loss or changing late delivery to on-time delivery does. [Scoring](../src/a4/mod.rs)
- **Karmanyaah Malhotra:** Calls are about 2.5% of unique generated traffic but about 40% of expected gross customer revenue under perfect delivery in a 10-second, 32-AS world. The corresponding gross pools are Web $17,920, Video $45,120, Calls $46,400, Trading $6,400, before fees and settlements. These are idealized expectations, not measured earnings; home-to-home traffic can pay both endpoints. [Rates and prices](../rules.json)
- **Karmanyaah Malhotra:** Tier-1's propagation delay fitting Web/Video deadlines does not guarantee delivery under congestion. Our healthy full-ring candidate run delivered about 82% of Amazon and 61% of Netflix company traffic on time. Improving our Netflix fraction from 60% to 90% while the other three stay at 60% increases our $600 contract share from $150 to about $257. [Recorded run](../examples/a4_switch/target/practice/full-tier1-healthy-candidate.json), [formula](../src/a4/mod.rs)

## 2026-11-09 ~23:30 CT — Tier-1 costs and selective dropping

- **Karmanyaah Malhotra:** Tier-1 costs us **$1.50/Mb in both directions**. Incoming traffic is not free. The implementation charges actual transmitted bytes on the Tier-1 links, including controller-generated traffic. [Rules](../rules.json), [fee calculation](../src/a4/mod.rs)
- **Karmanyaah Malhotra:** For pure Web/Video from our homes to remote homes, one on-time Mb sent through our Tier-1 link earns $1 and costs $1.50: a marginal loss of $0.50 before any other applicable revenue. Dropping it before Tier-1 transmission avoids both revenue and fee. The stated A4 score has no separate minimum-home-delivery floor. [Rules](../rules.json), [scoring](../src/a4/mod.rs)
- **Karmanyaah Malhotra:** For traffic already received from Tier-1, the fee is sunk. Dropping it does not refund that fee; delivering it on time recovers the home revenue. Therefore incoming and outgoing traffic require different decisions even though both directions are charged. [Fee calculation](../src/a4/mod.rs)
- **Karmanyaah Malhotra:** **Untested strategy:** selectively drop our outbound home-originated Web/Video only when it would use Tier-1. Do not generalize this to Calls, our company traffic, paid transit traffic, or traffic with usable peer routes: their home, company, or settlement value can justify carrying them. Validate the net utility in practice before enabling this policy.
- **Karmanyaah Malhotra:** **Untested competitive strategy:** R10 explicitly allows slowing competitors' company traffic into our homes, but this sacrifices our own home revenue. Any gain in company contract share must exceed that loss. This is distinct from exploiting the DSCP settlement inconsistency. [Rule book, R10](../CS356-A4-Handout-2026-11-07.pdf)
