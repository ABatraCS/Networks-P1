# Bargaining Theory and Negotiation Tactics of Internet Interconnection (Peering, Paid Peering, Transit)

Research date: 2026-11-18. Older sources are flagged with their year. Tags such as "(2010)" give the publication year of the underlying work.

## Q1. How do economic and game-theoretic models describe peering decisions, and what do they predict about who pays and when peering forms?

### Takeaway
The models agree on one core idea. Each side's next-best option sets the peering or paid-peering price: usually transit, plus any quality loss from using it. Leverage comes from (a) how substitutable transit is for direct interconnection and (b) how many alternative partners each side has. The Shapley-value models say losing any one partner costs very little once a network has many alternatives. Nash-bargaining models price peering by splitting the surplus over that outside option. A side whose transit alternative is poor, because of latency or quality needs or because the other side holds a "termination monopoly" over its own users, pays.

### Cited Findings
**Peering as a cost-saving choice against transit (the outside option)**
- GENESIS (2012) models each AS's "fitness" as net profit: transit revenue minus transit costs minus peering costs. A peering link is worth forming only if it cuts transit cost more than it costs to run. Default parameters were a transit price of $35–45/Mbps, a peering cost of α = $20/Mbps per iteration, and a Selective peering traffic-ratio cap of σ = 2.0. — [Lodhi, Dhamdhere, Dovrolis, GENESIS, INFOCOM 2012](https://www-old.caida.org/publications/papers/2012/genesis/genesis.pdf)
- BEREC (Dec 2024) says the IAS (access ISP) provider's bargaining power "is balanced by the extent to which it is a viable option for a CAP to use transit if the IAS provider declines to peer on a settlement-free basis." It repeats its 2017 conclusion that "the availability and pricing of transit might be expected to constrain negotiations over the settlement basis of peering agreements." — [BEREC Report on the IP-IC ecosystem, BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- BEREC lists several factors behind relative bargaining power: "the size of the players, the degree of substitutability between transit and peering, the cost structure of transit and peering, economies of scale, as well as market and technological developments." — [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- BEREC says power shifts toward the access ISP when quality matters. For streaming and cloud, "transit might not be a substitute for (direct) peering. This leads to a relative shift in bargaining power towards IAS providers." Substitution is also limited "if vertically integrated Tier 1 providers leverage their termination monopoly to transit." — [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- Cost structure creates a size asymmetry. Transit is a variable cost per Mbit/s, while peering is a fixed cost with falling per-Mbit/s cost. Small content providers therefore "rather use transit" and face "a relative bargaining disadvantage … compared to larger CAPs when trying to peer directly." — [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- BEREC also points to mutual dependence: content demand drives broadband demand and the reverse, so "it seems plausible to assume prima facie that overall there is a balance in the IP-IC bargaining relation." It names the "termination monopoly", countervailing power and customer switching barriers as the forces that can upset that balance. — [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- Practitioners explain the ratio rule through who pays to carry the traffic. With "hot potato" routing, the receiving network hauls the sender's traffic. If A is push-heavy and B pull-heavy, "Network B ends up paying for most of the backhaul costs… [and] may consider this 'unfair', and deny/terminate peering." (Steenbergen, NANOG 51, 2011) — [Steenbergen, "A Practical Guide to Peering", NANOG 51 (2011)](https://lafibre.info/images/peering/201101_nanog51_peering_guide.pdf)
- Norton's playbook notes that "transit is generally an order of magnitude more expensive than peering." That gap is what makes the peering decision worth fighting over. (Updated 2010; original 2002) — [Norton, The Art of Peering: The Peering Playbook](http://drpeering.net/white-papers/Art-Of-Peering-The-Peering-Playbook.html)

**Shapley-value settlement models (Ma, Chiu, Lui, Misra, Rubenstein; 2008–2010)**
- Ma et al. argue that bilateral deals made from each ISP's local view "encourage selfish routing strategies and discriminatory interconnections", lower aggregate profit, harm route stability and "balkanize" the Internet. Shapley-value profit sharing would lead selfish ISPs to a Nash equilibrium that maximizes aggregate profit and connectivity. Under Shapley, an ISP's profit is proportional to its contribution to the network's value. — [Ma et al., "Internet Economics: The Use of Shapley Value for ISP Settlement", IEEE/ACM ToN (2010)](https://www.cse.cuhk.edu.hk/~cslui/PUBLICATION/internet_economics.pdf)
- Eyeball and content model (NetEcon 2008): with inelastic users, an eyeball ISP's Shapley revenue is proportional to its customer count and does not depend on other eyeball ISPs. Its percentage revenue loss from losing a content peer is "inversely proportional to the square of the number of content ISPs it currently connects to." With elastic users, content and eyeball ISPs play symmetric roles. The authors offer the results as a guide for negotiating bilateral payments. — [Ma et al., "Interconnecting Eyeballs to Content: A Shapley Value Perspective on ISP Peering and Settlement" (2008)](https://dna-pubs.cs.columbia.edu/publication/596)
- Talk slides on the same work: "if an eyeball ISP leaves, the content ISP will lose 1/n² of its profit." — [Misra, WIE 2009 slides (CAIDA)](https://www-old.caida.org/workshops/wie/0909/slides/wie0909_vmisra.pdf)
- A later ToN paper in the series adds transit ISPs, uses the Level 3–Cogent de-peering as its motivation, and explains why zero-dollar peering and customer/provider deals could be stable in the early Internet. How to implement Shapley settlement in practice is left open. — [Ma et al., ToN (2010)](https://www.cse.cuhk.edu.hk/~cslui/PUBLICATION/internet_economics.pdf)

**Nash bargaining over paid ("premium") peering**
- Gyarmati, Laoutaris, Sdrolias, Rodriguez, Courcoubetis (arXiv 2014/2015) price premium direct peering between access ISPs and content providers with a Nash bargaining model. The model links service profitability (e.g., ad revenue), subscriber loyalty and interconnection costs. Fitted to the US, it gives video prices "that compare favorably with existing transit and paid peering prices". For high-profit, low-volume services such as search, the "fair" prices come out orders of magnitude above bandwidth prices. The authors conclude that disputes may need per-service rather than wholesale peering prices. — [Gyarmati et al., "From advertising profits to bandwidth prices", arXiv:1404.4208](https://arxiv.org/abs/1404.4208)

**Two-stage pricing games (Shrimali & Kumar)**
- Shrimali & Kumar (GameNets 2006) study linear pricing for carrying a peer's traffic as a two-stage sequential Nash game: first set prices, then route. — [Shrimali & Kumar, "Paid peering among Internet service providers", GameNets 2006](https://eudl.eu/doi/10.1145/1190195.1190207)
- Shrimali's follow-up paper (Netnomics, 2010) concludes that paid peering should be encouraged. — [Shrimali, "Competitive resource sharing by Internet Service Providers"](https://eprints.exchange.isb.edu/id/eprint/49/)

**Classic access-charge model**
- Laffont, Marcus, Rey and Tirole (RAND J. Econ., 2003) find that in a broad range of settings, backbones price to their own customers as if all of the customers' traffic were off-net (the "off-net-cost pricing principle"). The inter-backbone access charge then mostly decides how communication costs are split between websites and consumers, rather than total traffic. — [Laffont et al., "Internet interconnection and the off-net-cost pricing principle" (2003)](https://ideas.repec.org/a/rje/randje/v34y2003i2p370-90.html)

### Inferences
- The other side's walk-away option caps any price. A counterpart will not pay more per Mb than its alternative path costs plus the value it would lose from that path's worse quality. In a world where a Tier-1 reaches everything at a fixed per-Mb fee (as in the class game's R4/R11), that fee plus the on-time-delivery penalty of the Tier-1 path is the ceiling on paid peering or transit. The floor is the seller's own cost of carriage plus what it gives up.
- Leverage is asymmetric and depends on alternatives. Under the Shapley result, losing one partner costs a network roughly 1/n² of its revenue when it has n substitutes. A team connected to many neighbours can credibly walk away. A team that needs one specific partner, for latency, a unique route or a company contract, cannot.
- Ratio and "fairness" arguments are proxies for who carries traffic over distance. Paid-peering formulas that charge for the *excess* above a ratio (R17's paid-peering template) put this backhaul-cost logic directly into the contract.
- For high-value, low-volume traffic, Gyarmati et al. imply that a per-Mb price set from bandwidth cost leaves value uncaptured. Pricing on the value delivered fits better, for example on-time delivery that drives home or company revenue.

### Gaps
- I could not get the full text of Shrimali & Kumar (2006), so its equilibrium and welfare results are not verified here (paywalled; HTTP 403).
- I did not retrieve the full Gyarmati et al. text, so its disagreement point and bargaining-power parameters are not confirmed.
- Clark, Lehr, Bauer et al. on interconnection economics were not retrieved within the search budget.
- I found no standard published formula for the Nash split of paid peering with transit as the explicit disagreement point. The framing above is synthesized from BEREC and the general models.

## Q2. What do simulation studies find about which peering strategies maximise a network's profit?

### Takeaway
The agent-based models (GENESIS, ITER/"Internet is Flat") find that no peering policy is best for everyone. Small and mid-sized providers gain from more open peering. The largest providers lose fitness as openness rises. Past a threshold, open peering by everyone destroys transit revenue across the board ("transit stealing"). Outcomes depend heavily on the starting point and on who moves first. About 10% of runs never settle, and they cycle through Tier-1-style depeering disputes.

### Cited Findings
- **GENESIS: many equilibria, sensitive to order.** "GENESIS results in many distinct equilibria that are highly sensitive to initial conditions and the order in which ASes (agents) act… we cannot predict the properties of an individual AS," but properties of classes of ASes can be predicted. (2012) — [GENESIS, INFOCOM 2012](https://www-old.caida.org/publications/papers/2012/genesis/genesis.pdf)
- **GENESIS: oscillations look like real peering disputes.** "Oscillatory sample paths occur in about 10% of the runs, and they always involve tier-1 ASes, resembling the tier-1 peering disputes often seen in practice." In the mechanism, a Selective provider x gains tier-1 status and switches to Restrictive, then depeers z. Traffic then flows through y, so y's transit volume recovers and y depeers x. x drops back to tier-2, and the cycle repeats. 95% of cycles are shorter than 9 iterations. The authors compare these to the Cogent–Sprint (2008) and Level 3–Cogent (2005) depeerings. — [GENESIS, INFOCOM 2012](https://www-old.caida.org/publications/papers/2012/genesis/genesis.pdf)
- **GENESIS: transit providers play a roughly zero-sum game.** Under three sufficient conditions, transit providers are in a zero-sum game. In the simulations, total fitness "does not vary significantly across equilibria and the underlying game is approximately zero-sum." — [GENESIS, INFOCOM 2012](https://www-old.caida.org/publications/papers/2012/genesis/genesis.pdf)
- **GENESIS: the best openness depends on the network's tier.** σ is the allowed traffic-ratio threshold, so higher σ means more open peering.
  - T1 fitness falls steadily as σ rises.
  - T2 fitness peaks at σ ≈ 1–5. In that range T2s peer with similar-volume networks and big content providers, which cuts transit cost without losing customer revenue.
  - T3 fitness rises steadily but slowly.
  - Above σ ≈ 10, every provider class loses fitness. Providers start peering with stubs, which takes transit revenue from other providers ("transit stealing"). This sets off a positive feedback loop of collective openness.
  - With open peering, link density rose from 70% to 97%, average path length fell from 3.7 to 2.53 AS hops, and transit providers fell from 10% to 7% of ASes.
  - The openness that maximizes each class's fitness "closely matches that seen in real-world peering policies."
  — [GENESIS, INFOCOM 2012](https://www-old.caida.org/publications/papers/2012/genesis/genesis.pdf)
- **Peering strategy adoption by transit providers (2012).**
  - In PeeringDB, 70–80% of transit and access providers use Open peering.
  - In simulation, "79% of transit providers are attracted to Open peering." The cause is "economically-motivated strategy selection, myopic decisions, and a lack of coordination."
  - This pull toward Open "results in a loss of fitness for almost 70% of providers." Small providers gain and large providers lose.
  - The rule of thumb "do not peer with customers of a peer" acts as implicit coordination. If all providers use it, their aggregate fitness "approaches that under Selective peering."
  — [Lodhi, Dhamdhere, Dovrolis, "Analysis of peering strategy adoption by transit providers in the Internet", NetEcon 2012](https://www-old.caida.org/publications/papers/2012/analysis_peering_strategy_adoption/analysis_peering_strategy_adoption.pdf)
- **GENESIS-CBA (2013).** Adds a cost-benefit peering rule in which ASes form only links that raise their fitness. It again finds many equilibria that depend on initial conditions and move order. — [GENESIS-CBA, CAIDA (2013)](https://www-old.caida.org/publications/papers/2013/genesis-cba/)
- **"The Internet is Flat" (Dhamdhere & Dovrolis, CoNEXT 2010).**
  - The model compares a Hierarchical world (content providers source 10% of traffic and are present in 1 region) with a Flat world (60% of traffic, 6 regions, peering ratio threshold 10).
  - In Flat, the share of traffic crossing at least one small transit provider falls from 50–60% to about 40%, and for large transit providers from 60–75% to about 50%.
  - About 25% of traffic travels 2-hop paths, against almost none before. The cause is content providers peering directly with the destination's access or transit provider.
  - "Up to 17% of all traffic is flowing over unprofitable providers," against under 5% in Hierarchical. This raises the risk of mergers and a transit oligopoly.
  - There is "a strong positive correlation between the number of customers of a provider and its eventual fitness."
  — [Dhamdhere & Dovrolis, "The Internet is Flat" (2010)](https://www-old.caida.org/publications/papers/2010/internet_is_flat/internet_is_flat.pdf)
- **"Super-CP" scenario (same paper).** A single content provider that sources 60% of traffic and is present everywhere peers with every small transit provider. Large transit providers' revenues fall. Small transit providers earn only from their eyeball customers and get no transit revenue from the content provider. — [Dhamdhere & Dovrolis (2010)](https://www-old.caida.org/publications/papers/2010/internet_is_flat/internet_is_flat.pdf)

### Inferences
- A network that is small, or mid-sized with few customers, gains most from opening up its peering. A large network, or one earning from carrying others, should be selective. Peering with a partner's customers is the classic way to destroy a transit relationship.
- The models' oscillations (depeer, re-peer, depeer) are a warning for repeated short-term contracts. If each side answers the other's non-renewal by declining in turn, the system can cycle rather than settle. Simple shared norms ("don't peer with your peer's customers") worked as coordination devices in simulation.
- Because individual outcomes depend on path, being an early mover in forming useful agreements can matter more than finding the ideal policy.

### Gaps
- I did not retrieve the Lodhi et al. INFOCOM 2015 "Complexities in Internet Peering" work, which studies how well ratio-based selective peering predicts profit.
- These are calibrated simulations with stylized costs ($/Mbps per iteration). Their absolute numbers do not transfer.

## Q3. What negotiation tactics do practitioners describe, and what are their known risks?

### Takeaway
Norton's "Peering Playbook" (2002, updated 2010) is the standard list of tactics. Its own verdict on hardball tactics is that they rarely pay. Chicken (threatened depeering) "rarely increases revenue" for the aggressor. Traffic manipulation and bluffing work only until someone notices, and in a small community detection is costly. Tactics that add value to the deal, such as broader business arrangements, paid peering as a stepping stone and transit-to-peering migration contracts, are the ones described as working without lasting damage.

### Cited Findings
All Norton items below are from [Norton, The Art of Peering: The Peering Playbook (updated Aug 2010)](http://drpeering.net/white-papers/Art-Of-Peering-The-Peering-Playbook.html) unless another source is given. The 2002 original listed 19 maneuvers ([NANOG list, May 2002](https://mailman.nanog.org/pipermail/nanog/2002-May/152242.html)).
- **Transit with peering migration.** Buy transit from the target under a contract that converts to peering once prerequisites are met. Risk: the prerequisites change. In the Williams/Sprint case "the Sprint Peering Prerequisites had changed," which led to heated disputes.
- **End run.** Use NetFlow to find the target's largest traffic customers and offer them free peering or cheap transit. The goal is to "obviate the need for peering with the target ISP." Risk: a long, costly sales cycle.
- **Paid peering.** Peering where money changes hands or costs are split unevenly, often because of traffic imbalance. It is "sometimes positioned as a stepping stone toward the ultimate goal of free peering." Risks: fees continue until prerequisites are met, and there are fairness and net-neutrality objections.
- **Purchase transit only from large Tier 2s.** This avoids becoming a target's customer, because of the norm "Once a Customer, Never a Peer."
- **Chicken (de-peering).** Threaten or carry out de-peering to force new terms. Cases: Genuity/Exodus (late 1990s), Cogent vs Level 3, Cogent vs Sprint. Risks: both sides' customers are disrupted. "The aggressor of the Chicken Tactic rarely increases revenue from this tactic," and the loser often will not buy transit from the aggressor again.
- **Traffic manipulation.** Make the target's costs rise until peering looks cheaper. Methods include sending traffic over the target's transit path, withdrawing routes, AS-path prepending, replaying traffic and spider traffic. "Traffic manipulation stops about a month after peering is established." Norton calls the AS-prepending version "evil, clever, and anti-social." It needs spare capacity, and being caught is damaging in a small community.
- **Bluff.** Exaggerate future traffic or performance problems. If caught, future negotiations become harder, and a wrong guess can mean expensive transit bills.
- **Bait and switch.** Negotiate on the strength of a large parent company, then announce a much smaller set of routes. Norton groups such tactics as ranging from "merely deceptive to manipulative and unethical."
- **False peering outage.** Report to the target's NOC a "down" session that never existed, so the NOC sets one up. One European VP said their NOC calls these "another 19."
- **Leverage a broader business arrangement.** Pair peering with other purchases so the peer stays "cash flow neutral or slightly cash flow positive". The playbook says AOL reached Tier 1 status this way. No downsides are listed.
- **Other tactics:** direct approach, partial transit (BBC at LINX), wide open peering policy, massive colo build, aggressive traffic buildup, friendship-based peering, spam peering requests, the "honey" approach (advertise your content's draw), purchasing legacy peering. On legacy peering, most bilateral agreements have 30-day termination clauses, so peering may not survive an acquisition.
- **Tactics Norton reports don't work:** foreign PTTs using market dominance in new markets, "threatening litigation or government intervention," "public name-calling," blind requests to the largest peers, arrogance or showing ignorance, and not registering routes in routing registries.
- **Practitioner norms (Steenbergen, NANOG 51, 2011).**
  - Many networks ban being a customer and a peer at the same time, because "it is possible to rig the BGP announcements to achieve free transit."
  - Once a network becomes large, "potential peers are often viewed as potential customers instead."
  - "Traffic ratios are both extremely popular, and hotly contested/hated." In "The Folly of Traffic Ratios", the content side may see ratio rules as "an excuse not to peer… with no technical or financial merit".
  - IXPs offer "little or no control over the traffic being exchanged, allowing one member to congest the port of another."
  — [Steenbergen, NANOG 51 (2011)](https://lafibre.info/images/peering/201101_nanog51_peering_guide.pdf)
- **De-peering norms, from an interview study (Meier-Hahn, HIIG, 2017).**
  - "De-peering is not common." De-peering to protect the network (spam, DDoS, bad route announcements, a peer not delivering promised capacity) is widely accepted. De-peering for commercial reasons is contentious.
  - A peer that starts peering with one's customers, or that becomes a direct competitor, is a commercial trigger.
  - After a demand for payment, the de-peered side either accepts market terms ("the party that needs the connection becomes the customer"), absorbs the loss, or challenges the terms publicly or with regulators.
  - "De-peering between Tier 1 networks is practically impossible."
  — [Meier-Hahn, "The secrets of de-peering", HIIG (2017)](https://hiig.de/en/the-secrets-of-de-peering)
- A NANOG participant called depeering "always a gamble and, as such, is to be generally avoided as unnecessary risk" during the 2005 Cogent–Level 3 dispute. — [NANOG community thread, "Cogent/Level 3 depeering" (2005)](https://community.nanog.org/t/cogent-level-3-depeering/31422)

### Inferences
- The tactics that last *add value or reduce the other side's risk*: migration clauses, stepping-stone paid peering, bundling. The tactics that backfire *raise the other side's costs or deceive it*: chicken, manipulation, bluff, bait and switch. Their payoff is short-lived, and they damage reputation in a small, repeated community.
- In a game with short fixed terms that renew by default, "paid peering as a stepping stone" has a natural shape. Start with a priced term, then lower the price or move to settlement-free at renewal once measured traffic proves the partner's claims. This also lowers the cost of a bluff being exposed.
- Under the "once a customer, never a peer" norm, the label you accept first (customer, peer, provider) anchors later negotiations. Choose it deliberately.
- Traffic-ratio clauses invite manipulation. If a paid-peering contract pays on the excess over a ratio, expect the other side to push its ratio toward the threshold.

### Gaps
- I did not find a dedicated, citable NANOG or Global Peering Forum talk on negotiation tactics after 2011 within the search budget.
- I found no data on how often each Norton tactic succeeds. The evidence is anecdotal.

## Q4. How have depeering threats and deliberate congestion been used as leverage, and how did customers, regulators and the press respond?

### Takeaway
After the mid-2000s depeering fights, mostly Cogent's, leverage moved from disconnection to congestion: "congestion is the new de-peering." In 2013–14, US access ISPs let interconnects with transit carriers of Netflix traffic (Cogent, Level 3) run full at peak. Customers saw sub-broadband speeds for about a year until Netflix paid for direct interconnection, after which speeds recovered. The congestion tactic worked commercially for access networks with local market dominance. It also drew measurement studies, an FCC inquiry, public blame campaigns and, in Europe, regulator and court cases. The European rulings split: Swiss regulators ordered settlement-free peering, while German courts upheld Deutsche Telekom's paid interconnection.

### Cited Findings
**Depeering (2005–2009)**
- On 5 Oct 2005, Level 3 stopped exchanging traffic with Cogent, and some customers lost reachability. Cogent publicly asked Level 3 to restore the link before talks continued. — [btw.media analysis (automated-style source; verify)](https://btw.media/en/cogent-level3-2005-depeering-reachability-accountability)
- A NANOG post described Cogent shifting "100% of the traffic to their (3) peers, which become severely congested." — [NANOG, Oct 2005](https://seclists.org/nanog/2005/Oct/338)
- Cogent has also had public peering disputes with AOL (2003), France Telecom (2006), Limelight (2007), Telia (Mar 2008) and Sprint (2008). Cogent and Hurricane Electric have not peered over IPv6 since 2009, so IPv6 traffic cannot flow directly between them. In 2009 HE sent Cogent a cake inviting it to peer. — [Wikipedia, Cogent Communications](https://wikipedia.com/wiki/Cogent_Communications); [Data Center Knowledge (2009)](https://www.datacenterknowledge.com/archives/2009/10/22/peering-disputes-migrate-to-ipv6)
- GENESIS notes that the Cogent–Sprint peering ended in 2008 and was later restored. — [GENESIS (2012)](https://www-old.caida.org/publications/papers/2012/genesis/genesis.pdf)

**Congestion as leverage (US, 2013–2014)**
- M-Lab (Oct 2014): customers of AT&T, Comcast, CenturyLink, Time Warner Cable and Verizon saw "continual sub-broadband performance from early 2013 until late February 2014", through transit ISPs Cogent, Level 3 and possibly XO. The degradation was "nearly always diurnal", worse at peak. The evidence "points to business relationships between ISPs, and not to a systemic technical failure." M-Lab did not have the contract terms. — [M-Lab, "ISP Interconnection and its Impact on Consumer Internet Performance" (2014)](https://www.measurementlab.net/publications/isp-interconnection-impact.pdf); [M-Lab blog](https://measurementlab.net/blog/2014_interconnection_report)
- Press materials said download speeds for major ISPs were under 0.5 Mbps for months at a time. — [New America OTI](https://newamerica.org/oti/isp-interconnection-and-its-impact-on-consumer-internet-performance)
- Coverage was contested. One outlet said M-Lab "flatly disproved" Verizon's claim of no congestion. — [Data Center Knowledge](https://www.datacenterknowledge.com/networking/major-us-isps-provide-connection-speeds-below-broadband-report). Another argued the harm came from Netflix's own routing choices. — [StreamingMediaBlog (Rayburn)](https://www.streamingmediablog.com/2014/10/mlab-netflix-routing-decisions.html)
- Level 3 (May 2014) reported 51 peers in 45 cities over more than 1,360 10GE ports at 36% average use. It had congested ports with 12 of those peers. The 6 large ones were all consumer broadband networks with a dominant or exclusive local market share. There were no congested peers where consumers had broadband choice, such as the UK. Comcast replied on NANOG that there was "no congestion" with Level 3 and that it has "over 40 balanced peers". Others on NANOG said traffic asymmetry and ratio requirements set off the refusals. — [NANOG thread "Observations of an Internet Middleman" (2014)](https://mailman.nanog.org/pipermail/nanog/2014-May/067153.html); [mirror of Level 3 post](https://reads.mhlakhani.com/posts/582127219_10152431322507220)
- **Resolution by payment.** In Feb 2014 Comcast and Netflix signed a multi-year direct interconnection deal with undisclosed terms and "no preferential network treatment." — [Advanced Television (Feb 2014)](https://www.advanced-television.com/2014/02/24/comcast-netflix-agree-improved-streaming-deal). Netflix speeds on Comcast reportedly rose about 65% afterward (single report). — [Advanced Television (Apr 2014)](https://www.advanced-television.com/2014/04/15/netflix-speeds-up-65-after-comcast-deal). Netflix also agreed to pay Verizon. — [Lincoln Daily News/Reuters (Jun 2014)](https://archives.lincolndailynews.com/2014/Jun/14/News/business_g.shtml)
- **Public pressure.** In June 2014 Netflix showed customers a message: "the Verizon network is crowded right now." Verizon sent a cease-and-desist letter demanding its removal and a list of affected customers. Netflix said its "small scale test" would end June 16, 2014. Reports said the messages were also rolling out on other ISPs. — [TechCrunch](https://techcrunch.com/2014/06/05/netflix-error-blames-verizon-for-playback-issues-verizon-responds-with-legal-threats); [Engadget](https://www.engadget.com/2014/06/05/verizon-issues-netflix-with-cease-and-desist/); [StreamingMediaBlog](https://www.streamingmediablog.com/2014/06/netflixs-network-congestion-message-rolling-networks-just-verizon.html)
- **Regulator.** In June 2014 FCC Chairman Wheeler asked ISPs and content companies for interconnection details. He was "not suggesting that any company is at fault." — [Techdirt](https://www.techdirt.com/2014/06/13/fcc-begins-investigating-comcast-verizon-making-netflix-pay-to-avoid-congestion/); [eWeek](https://www.eweek.com/networking/fcc-s-wheeler-says-he-s-looking-into-the-isp-netflix-issue/). ISP-side analysts (ITIF) argued ISPs deliver about 101% of advertised speeds and that problems stem from specific business disagreements. — [ITIF](https://itif.org/publications/interconnection.md)
- BEREC (2017, restated 2024) notes that the 2013–14 US disputes "involved mutual recriminations… about which party caused the congestion." — [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)

**Congestion as leverage (Europe, 2017–2026)**
- BEREC lists Init7 vs Swisscom, DFN vs Deutsche Telekom, Hetzner vs DT and a confidential case vs DT. In each, incumbents allegedly "extract additional rents… by offering uncongested alternative routes… in return for payments."
- The pattern stakeholders describe: let the link to the Tier-1 transit provider congest "artificially", then sell "premium transit" at "five times higher than competitive transit prices" ("transit charges are used to 'mask' termination fees"). This premium transit reaches only the ISP's own users.
- A related variant is refusing settlement-free peering at home while peering for free abroad, which forces "tromboning."
- Some ISPs refused upgrades even when the content provider offered to pay the full cost, because they "would prefer to generate recurring revenues."
- The Dutch regulator ACM found in a CDN case that Tier-1 capacity was kept "(artificially) scarce in order to prevent the use of (partial) transit … from becoming a substitute for direct interconnection with DT."
- ISPs counter that content providers deliberately route over congested links. BEREC doubts this is plausible.
— [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- HIIG's interviews found the same shift. Large networks avoid formal de-peering because it looks like abuse of power and let degraded capacity do the work instead: "better for me to appear incompetent rather than actively seeking to extract a rent." — [Meier-Hahn, HIIG (2017)](https://hiig.de/en/the-secrets-of-de-peering)
- **Deutsche Telekom vs Meta.**
  - Meta stopped paying and cut its direct peering with DT, moving to transit partners. It called DT's fees "unprecedented and unacceptable." — [DCD](https://www.datacenterdynamics.com/en/news/deutsche-telekom-slams-meta-as-direct-peering-agreement-ends/)
  - The Cologne Regional Court (May 2024, 33 O 178/23) ordered Meta to pay about €20M. It held that by continuing to send traffic after new terms were announced, Meta implicitly agreed to them, and that "peering or transit" labels were irrelevant. — [Telekom newsroom](https://www.telekom.com/en/newsroom/latest-updates/news/2024/5/cologne-regional-court-rules)
  - OLG Düsseldorf (10 Feb 2026) upheld that ruling and awarded more than €30M for Mar 2021–Aug 2024. It found no abuse of dominance. Meta is "reviewing its legal options." — [ifun.de](https://www.ifun.de/urteil-zur-netzneutralitaet-telekom-darf-bei-meta-die-hand-aufhalten-274419/); [MLex](https://www.mlex.com/mlex/amp/articles/2439422)
- **Coalition complaint against DT.** In April 2025 epicenter.works, GFF, vzbv and Barbara van Schewick complained to the Bundesnetzagentur. They allege DT creates artificial congestion and charges interconnection "several times higher than the market price." — [Stanford CIS](https://cyberlaw.stanford.edu/blog/2025/05/no-two-tier-internet-coalition-files-complaint-against-deutsche-telekom). As of 2026 no decision had been reported. — [epicenter.works (2026)](https://epicenter.works/en/content/telekom-annual-general-meeting-2026-broken-internet-and-who-pays-for-it)
- **Korea.**
  - SK Broadband won at first instance against Netflix (June 2021) on network usage fees. The parties settled in Sept 2023 with undisclosed compensation and no agreement on the principle. — [Next TV](https://nexttv.com/news/netflix-settles-network-usage-dispute-with-koreas-sk-broadband); [Korea Herald](https://www.koreaherald.com/article/3217447)
  - Twitch left Korea, citing network fees "ten times higher than most other countries". Critics said management problems also played a part. — [Light Reading](https://www.lightreading.com/video-streaming/twitch-to-exit-korea-blaming-prohibitively-high-bandwidth-fees)

### Inferences
- Congestion leverage works when the congesting side controls the only path to users the other side must reach, and quality matters. That describes the 2013–14 US access ISPs, which had local market dominance. Level 3 reported no congested peers in competitive markets. Without that bottleneck, the target reroutes through transit and the congesting side simply loses traffic.
- Congestion is attractive because it can be denied ("appear incompetent"). It still leaves measurable traces: diurnal patterns, ratio data, third-party measurement. Once those are published, the dispute turns into a public blame contest. In the class game, R10 explicitly allows slowing other ASes' company traffic into your homes, but it costs you home revenue and "shows on their meter readings."
- Paying to end congestion did resolve disputes (Netflix–Comcast, Netflix–Verizon, SKB–Netflix). Each payment also set a precedent that the bottleneck holder could raise at renewal.
- Cutting a link entirely (Meta–DT) did not free the content side from paying. A German court held that continuing to send traffic after new terms were announced was acceptance. Continuing to use an interconnection after the other side announces new terms can therefore count as agreement.

### Gaps
- The terms of Netflix's 2014 payments to Comcast and Verizon were never disclosed.
- How the Level 3–Cogent (2005), Cogent–Sprint (2008) and Cogent–Telia (2008) disputes were resolved is not fully documented in what I retrieved.
- The Bundesnetzagentur decision on the 2025 complaint against DT had not been reported as of the sources found.

## Q5. What reputational, contractual or regulatory limits constrain hardball interconnection tactics?

### Takeaway
In the US, the only federal check on interconnection hardball, the FCC's 2015 case-by-case complaint authority, was removed in 2017. Its 2024 revival was struck down in January 2025. In Europe the regulators' position is that "the market works" plus case-by-case review. Outcomes depend on the country: Swiss authorities ordered settlement-free peering, while German courts enforced paid interconnection. The EU Digital Networks Act debate in 2025–26 is over whether to add a voluntary or binding dispute mechanism. The more consistent limits are reputational and contractual. Peering communities are small and repeated, deception is remembered, aggressors in depeering fights rarely gain, and public blame campaigns draw legal threats.

### Cited Findings
**United States**
- The 2015 Open Internet Order did not set bright-line interconnection rules. The FCC would instead hear complaints and resolve interconnection disputes case by case under Communications Act §§201–202. The conduct rules themselves did not apply to interconnection. — [DWT summary (2015)](https://www.dwt.com/blogs/media-law-monitor/2015/06/landmark-open-internet-order-released-by-fcc); [FCC stay order DA 15-563](https://docs.fcc.gov/public/attachments/DA-15-563A1.pdf)
- The December 2017 Restoring Internet Freedom Order vacated the 2015 Order and removed FCC authority over Internet interconnection. Enforcement fell to the FTC under FTC Act §5 (FCC–FTC MOU). — [CRS IF10955 (2019)](https://www.everycrsreport.com/files/2019-04-10_IF10955_28df1fa23aed396de84779d7925af7dd12e8b41a.html); [FCC-FTC MOU 2024 reference](https://docs.fcc.gov/public/attachments/DOC-402253A2.pdf)
- The FCC reclassified broadband in 2024 (Safeguarding Order, effective July 22, 2024). The Sixth Circuit struck the order down on Jan 2, 2025 (*Ohio Telecom Ass'n v. FCC*), holding that broadband is an "information service." Relying on *Loper Bright*, it said the FCC "lacks the statutory authority to impose its desired net-neutrality policies." — [CRS LSB11264](https://www.everycrsreport.com/reports/LSB11264.html); [DWT (2025)](https://www.dwt.com/blogs/broadband-advisor/2025/01/6th-circuit-fcc-net-neutrality-order)
- Some state net-neutrality laws (e.g., California, Washington) are unaffected by the Sixth Circuit ruling. — [Perkins Coie](https://perkinscoie.com/insights/update/why-fccs-net-neutrality-rules-were-struck-down)

**Europe**
- BEREC (2012, 2017, 2024) consistently finds the IP-IC market "still driven by functioning market dynamics and by the cooperative behaviour of market players."
  - The European peering and transit market "is still competitive."
  - Stakeholders "typically did not call for regulation but suggested monitoring and a case-by-case assessment."
  - The tools available are NRA data collection, competition law and possibly Article 26 EECC dispute resolution.
  - The Open Internet Regulation covers "the part of the internet value chain for which the IAS provider is responsible."
  - Upgrading interconnection links costs "very low" amounts.
  — [BEREC BoR (24) 177](https://www.berec.europa.eu/system/files/2025-01/BoR%20%2824%29%20177_BEREC%20Report%20on%20the%20IP-IC%20ecosystem_0.pdf)
- Paid peering is common at large European ISPs. Cloudflare, citing ARCEP, says paid peering applied to 48% of the main French ISPs' traffic, while 99% of Cloudflare's own relationships are settlement-free or low-cost. These figures come from an advocacy submission. — [Cloudflare response to BEREC consultation (2024)](https://www.berec.europa.eu/system/files/2024-12/BoR%20PC09%20%2824%29%2023_Cloudflare.pdf)
- **Switzerland.** The Federal Administrative Court (2020) found Swisscom had a "technical monopoly for access to its end customers." On 19 Dec 2024 ComCom ordered Swisscom to peer with Init7 on a zero-settlement basis. The order could still be appealed. — [Init7/ComCom press release (Dec 2024)](https://blog.x-way.org/stuff/241223-mm-init7-comcom-orders-swisscom-must-operate-zero-settlement-peering-with-init7-en.pdf); [NANOG thread](https://community.nanog.org/t/init7-wins-peering-case-against-swisscom/52941)
- **Germany** went the other way. OLG Düsseldorf (Feb 2026) found no abuse of dominance in DT's paid interconnection with Meta, and held that DT provides "an independent, valuable service." — [ifun.de](https://www.ifun.de/urteil-zur-netzneutralitaet-telekom-darf-bei-meta-die-hand-aufhalten-274419/)
- **EU Digital Networks Act (2026).** A March 2026 analysis says the Commission proposal imposes no network fees and "nor a binding dispute resolution mechanism for IP interconnection." It is voluntary cooperation or conciliation. — [Cullen International (Mar 2026)](https://www.cullen-international.com/news/2026/03/The-DNA-explained--voluntary-cooperation-on-IP-interconnection--no-network-fees.html). Critics say "new IP interconnection dispute resolution mechanisms" remain in Arts. 191–193. — [Euronews (Feb 2026)](https://www.euronews.com/2026/02/03/digital-networks-act-backdoors-for-network-fees-and-more). ISOC (Nov 2026) says the Parliament rapporteur's report does not rule out binding dispute resolution and urges that it be dropped. — [Internet Society (Nov 2026)](https://internetsociety.org/blog/2026/11/digital-networks-act-the-european-parliament-must-correct-course). CCIA argues mandated dispute resolution "inevitably leads to EU-wide network fees." — [CCIA Europe (Oct 2025)](https://ccianet.org/wp-content/uploads/2025/10/Why-mandating-IP-dispute-resolution-inevitably-leads-to-EU-wide-network-fees-CCIA-Europe.pdf)

**Reputational and contractual limits**
- Norton: the aggressor in Chicken "rarely increases revenue," and the losing side often will not buy transit from it again. Detected traffic manipulation is damaging "in a small community." "Threatening litigation or government intervention" and "public name-calling" are listed among tactics that don't work. — [Norton Playbook (2010)](http://drpeering.net/white-papers/Art-Of-Peering-The-Peering-Playbook.html)
- Most bilateral peering agreements have 30-day termination clauses, so peering is fragile and renegotiation pressure is constant. — [Norton Playbook (2010)](http://drpeering.net/white-papers/Art-Of-Peering-The-Peering-Playbook.html)
- HIIG: formal de-peering for commercial reasons "looks like abuse of power." Escalating to the public "forces parties to justify their actions," and regulatory intervention "remains more a threat than a common outcome." Published peering policies partly signal impartiality to regulators. — [Meier-Hahn, HIIG (2017)](https://hiig.de/en/the-secrets-of-de-peering)
- Public blame by the content side draws legal pushback, as in Verizon's cease-and-desist to Netflix in 2014. — [TechCrunch (2014)](https://techcrunch.com/2014/06/05/netflix-error-blames-verizon-for-playback-issues-verizon-responds-with-legal-threats)

### Inferences
- Without a regulator, the effective limits on hardball are the counterparty's outside options (transit), the repeated-game reputation cost, and visibility (measurement, published statements). In the class game, R33 is a regulator-like check of its own. The course flags agreements "whose payments are far from the value of the traffic they metered." Prices far above the value of the traffic carried, the in-game version of the 5× "premium transit", are therefore exposed to reversal.
- The game's auto-renew-unless-declined rule (R19) makes non-renewal a cheap, credible, lawful depeering threat. The research suggests using it sparingly. Both sides lose during the gap, aggressors rarely gain, and tit-for-tat non-renewals can cycle, as in GENESIS. A better use is to put the price step and the conditions for moving to settlement-free into the renewal terms.
- Fixed short terms limit hold-up. A bad deal lasts at most `agreements.max_term_rounds`. A counterpart's willingness to pay can be tested with a short priced term before anyone commits to a longer one.

### Gaps
- I did not retrieve the 2015 FCC Order's interconnection paragraphs directly. The case-by-case description relies on law-firm summaries and an FCC stay order.
- Whether California's SB 822 covers interconnection specifically was not verified in this session.
- The final text of the DNA after Parliament and Council positions is unsettled as of Nov 2026.
- Whether Swisscom appealed the Dec 2024 ComCom order, and with what result, was not confirmed.
