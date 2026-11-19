# When settlement-free peering becomes paid peering or transit (real internet)

Source-quality legend: **[P]** = primary document read in full (policy text, paper,
survey, company letter); **[N]** = news or analyst page read in full; **[S]** = seen only
through a search-result summary, page not opened, so treat wording as approximate.
Dates of data are given inline; anything before 2020 is flagged as old.

## Q1. What settlement-free peering (SFI) requirements do large networks publish?

### Takeaway
Large access and backbone networks publish gatekeeping criteria, not prices: a minimum
traffic volume (now tens of Gbps for US eyeball networks), a ratio cap (1.8:1 to 3:1,
with 2:1 the usual figure), 4 to 6+ geographically spread interconnection points, a
national backbone, on-net-only routes, and "not our customer". Failing them sends the
applicant to a paid product ("Wholesale Internet Access", transit, or paid ports). Meeting
them never guarantees peering.

### Cited Findings
**Comcast AS7922 (policy effective 24 April 2026) [P]**
- Applicant must run a "US-wide IP backbone whose links are primarily 100 Gbps or greater" — [Comcast SFI Policy, 2026 revision](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf)
- Minimum **four** "geographically diverse locations", typically at least one east coast, one central, one west coast, chosen from 10 metros (NYC/Newark, Ashburn, Atlanta, Miami, Chicago, Denver, Dallas, Los Angeles, Palo Alto/San Jose, Seattle) — [same](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf)
- Traffic "must be on-net only and must amount to at least **20 Gbps average in the dominant direction** for at least the three-month period prior to applying"; at least 10 Gbps of interconnection bandwidth at each point — [same](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf)
- Ratio test is qualitative: a "general balance of inbound to outbound traffic" for the prior three months, and "The network cost burden for carrying traffic between networks shall be similar to justify SFI." Exceptions only for security/stability benefits (root DNS, RIRs) at Comcast's sole discretion — [same](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf); the web version uses the same "general balance" wording — [Comcast peering page](https://www.xfinity.com/peering) [S]
- A network that is a Comcast customer for dedicated/wholesale IP "may not simultaneously be a settlement-free network peer"; peer may not sell transit "providing connectivity only to AS7922"; non-US applicants must give Comcast reciprocal SFI in their home markets; joint capacity reviews and "timely capacity augmentation" required — [same](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf)
- Exit to a paid product is written into the policy: "Applicants not matching this policy may apply for Wholesale Internet Access services." — [same](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf)

**AT&T AS7018 (effective 1 March 2016; old but still the posted policy) [P]**
- Six US interconnection points (two east, two central, two west) from 9 metros, plus two non-US points on separate continents; US backbone links of 10 Gbps or more; at least 10 Gbps at each US point — [AT&T Global IP Network Peering Policy](https://www.corp.att.com/peering/)
- Volume: "an average of at least **30 Gbps in the dominant direction**", on-net only, measured in the busiest hour of the month — [same](https://www.corp.att.com/peering/)
- Ratio: "no more than **2:1 (traffic in:out of AT&T)** on average each month" plus "a reasonably low peak-to-average ratio"; peers over 2:1 "will be required to work cooperatively with AT&T to take suitable actions to balance transport costs" — [same](https://www.corp.att.com/peering/)

**Verizon Business AS701 / AS702 / AS703 (no date on page; trunk sizes such as OC-192 suggest the text is old) [P]**
- AS701 (US): ratio "roughly balanced and shall not exceed **1.8:1**"; at least **1,500 Mbps** in each direction; facilities in at least 25 US states and a node in each of 8 regions; backbone trunks of at least 9,953 Mbps (OC-192); must provide transit to 1,500 unique networks — [Verizon interconnection policy](https://www.verizon.com/business/terms/peering/)
- AS702 (Europe): 9 countries, STM-16 trunks, 150 Mbps minimum, 100 transit networks. AS703 (Asia-Pacific): 3 countries, OC-12, 30 Mbps, 10 networks — [same](https://www.verizon.com/business/terms/peering/)
- Status reviewed periodically and within 30 days of a change of control; requests at most once per calendar quarter; Verizon may discontinue SFI "in its sole discretion" — [same](https://www.verizon.com/business/terms/peering/)

**Arelion (ex-Telia Carrier) AS1299 (document dated 01.03.22) [S]**
- "The ratio of inbound to outbound traffic shall not exceed **3:1**"; traffic must be "distributed equitably regionally and locally"; one ASN per region; 24x7x365 NOC — [Arelion Peering Policy PDF](https://www.arelion.com/dam/jcr:58bcf8cb-7cd2-4108-a5d9-e65bc2a01bb5/Arelion%20%20Peering%20Policy%20Clean%20%2812.22.pdf)

**Cross-network summaries**
- Faratin, Clark et al.: for very large networks "the traffic ratio requirement is usually 2:1, and sometimes 1.5:1"; typical requirement of at least three peering links (east, west, central), very large networks may require three continents; volume thresholds "measured in gigabits per second"; also backbone link size, transit to a minimum number of prefixes/ASes, and "not be a customer" — [Faratin et al., TPRC 2007 extended version](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P] (published as [Communications & Strategies no. 72, 2008](https://ideas.repec.org/a/idt/journl/cs7203.html)); data is ~2007, old
- The stated rationale for ratios is cost-sharing under hot-potato routing: the sender hands traffic off at the nearest point and "the receiver" carries most of the distance, so "many broadband providers use the ratio requirement to disqualify peers" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Counter-view: DrPeering (W. Norton) argues ratios are "a poor indicator of relative value" because the traffic is requested by the receiver's own customers, and that ratios serve "to deny peering with others that do not look like them" — [The Folly of Peering Ratios](https://www.drpeering.net/white-papers/The-Folly-Of-Peering-Ratios.html) [S]; [DrPeering FAQ](https://drpeering.net/FAQ/What-are-Peering-Traffic-Ratios.php) [S]
- Ratio caps are typically quoted as Out:In "Not to Exceed" (e.g. 2:1) on aggregate traffic — [DrPeering FAQ](https://drpeering.net/FAQ/What-are-Peering-Traffic-Ratios.php) [S]
- Comcast told the FCC in 2010 that a roughly 2:1 ratio was "well within" industry bounds for "roughly balanced", and that in "almost all cases" its fee-free reciprocal agreements did not approach 5:1 — [Broadcasting & Cable, 2010](https://www.broadcastingcable.com/news/comcast-defends-traffic-level-face-level-3-complaint-58243) [S]
- Peering with an open-policy content network looks very different: Cloudflare reports an open policy with settlement-free peering to 12,000+ networks, but says it buys transit to reach "many European incumbents [that] won't peer settlement-free" — [Cloudflare blog, 8 May 2023](https://blog.cloudflare.com/eu-network-usage-fees) [N]

### Inferences
- Thresholds scale with the gatekeeper's size and age of the policy: Verizon's 1.5 Gbps (old) vs AT&T's 30 Gbps (2016) vs Comcast's 20 Gbps (2026). Volume is measured in the **dominant direction**, so a content-heavy applicant can pass the volume test and still fail the balance test.
- The ratio cap is the main trigger that converts a peer into a payer: every published policy pairs it with discretion ("sole discretion", "may modify at any time"), so the bigger side can move the line.
- The "customer cannot be a peer" clause protects transit revenue: a network will not give free what it already sells.

### Gaps
- Did not retrieve current Lumen/Level 3 (AS3356) or Deutsche Telekom (AS3320) peering policy text; DT's numeric criteria are not documented here.
- Arelion's 3:1 figure comes from a 2022 PDF seen only via search; current version unconfirmed.
- Verizon page carries no effective date; its numbers may be decades old.

## Q2. What is paid peering, how is it priced versus transit, and who pays?

### Takeaway
Paid peering is technically identical to peering (each side sees only the other's
customer routes, not the whole internet) but one side pays. Today the payer is almost
always the net **sender** (content/CDN or a transit carrier full of content) and the payee
the net **receiver** (eyeball/access network). It is priced per Mbps at the 95th
percentile, like transit, either on all traffic or on the excess above a ratio, and the
buyer's logic is that it must cost less than the transit it replaces.

### Cited Findings
- Definition: Paid peering ("Settlement Based Peering") "is identical to settlement free peering in terms of how prefixes are announced and traffic is forwarded. What differs is that the traffic is no longer exchanged without payment" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Why it emerges: when an eyeball network refuses SFI to a content provider, the alternatives are forcing the content provider to buy full transit from the eyeball (which it does not need: "It does not need access to all of the Internet, but only to the cone of prefixes that belong to the eyeball network"), or both buying third-party transit. Paid peering "leaves both parties better off", and "the obvious path is to see if a payment that is **less than the cost of the transit payment** can be negotiated for direct peering" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Who pays has inverted over time: dial-up eyeball ISPs bought transit; "the rise of the large, broadband provider ... redefined the character of an eyeball network, shifting the expectation from paying transit to negotiating to be paid" — [Faratin et al., fn. 20](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Remedy for out-of-ratio peers has moved from technical (demand cold-potato routing) to financial: with a formal contract "the remedy for non-conformance is pre-negotiated ex ante and B just sends A a bill" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Ratio/excess structure: "Some ISPs peer without settlement up to a set traffic ratio" (DrPeering's example is **4:1**) "then de-peer or negotiate usage-based pricing per Mbps beyond it" — [DrPeering, A Business Case for Peering](https://drpeering.net/white-papers/A-Business-Case-For-Peering.php) [P]
- Partial transit (a neighbour of paid peering): sells routes to a subset of the internet, or one direction only; "the price for partial transit will usually be **less than half** the cost of a comparable amount of full transit"; also used "to help a network balance peering ratios", since out-of-ratio peers "risk being 'de-peered' or paying overage penalties" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Billing method: 5-minute samples, sorted at month end, the 95th percentile sets the billed Mbps; used for transit "(or paid peering)"; commits lower the unit price but create a minimum charge — [DrPeering, A Business Case for Peering](https://drpeering.net/white-papers/A-Business-Case-For-Peering.php) [P]. Transit providers usually bill the **max** of in and out 95th percentiles (less commonly average or sum), with a pre-agreed excess rate above the commit — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Comcast–Netflix (2014) was priced "on a per Mbps sustained model, also known as 95/5 or 95th percentile", with install, packet-loss and latency SLAs and dedicated capacity — [Rayburn, StreamingMediaBlog, Feb 2014](https://www.streamingmediablog.com/2014/02/heres-comcast-netflix-deal-structured-numbers.html) [N]
- Anecdotal price points (old, low confidence; message-level attribution not verified): a 2012 NANOG poster said he would charge CDNs "about 2USD per Mbps, with a minimum of 1Gbps"; a 2014 NANOG poster contrasted $4/Mbps paid peering with $10/Mbps transit and said paid peering is typically cheaper for the content side than transit — [NANOG list, May 2012](https://seclists.org/nanog/2012/May/23) [S]; [NANOG list, May 2014](https://lists.nanog.org/archives/list/test@lists.nanog.org/message/YYOCEP3YTE5HQNABH742DAN2FFUHMN4H) [S]
- Where the receiver has a terminating monopoly, asks exceed transit: Cloudflare says incumbent telcos' asking prices are "many multiples" of transit for a similar service — [Cloudflare blog, 2023](https://blog.cloudflare.com/eu-network-usage-fees) [N]; epicenter.works says Deutsche Telekom's interconnection prices "are several times higher than the market price" — [epicenter.works, May 2025](https://epicenter.works/en/content/no-two-tier-internet-complaint-against-deutsche-telekom) [N]
- How the payer side is told about it (framing): Comcast calls its paid product "commercial interconnection"/"wholesale ports" and argues CDNs "typically buy paid interconnection"; a sender "significantly out of balance" is expected "to remedy the situation or pay settlements" — [Comcast letter to FCC, 30 Nov 2010](https://corporate.comcast.com/comcast-voices/comcasts-letter-to-fcc-on-level-3) [P]. AT&T: work "cooperatively ... to balance transport costs" — [AT&T](https://www.corp.att.com/peering/) [P]. Netflix stressed it "receives no preferential network treatment" — [PCWorld, Feb 2014](https://www.pcworld.com/article/2100600/comcast-netflix-reach-interconnection-deal.html) [N]
- Prevalence: in PCH's 2016 survey of 1,935,822 agreements, only 403 (**0.02%**) had asymmetric terms (paid peering / "on-net routes" or one-sided minimum requirements), down from 0.27% in 2011; 99.98% were symmetric with no settlements — [PCH 2016 Survey of Interconnection Agreements](https://www.pch.net/resources/Papers/peering-survey/PCH-Peering-Survey-2016/PCH-Peering-Survey-2016.pdf) [P]

### Inferences
- The two standard pricing shapes are (a) per-Mbps 95th-percentile on all traffic in the dominant direction (Comcast–Netflix style, effectively "transit to one network's customers"), and (b) free up to a ratio, then per-Mbps on the excess (DrPeering's 4:1 example; Cogent–Level 3 2005 "payments ... if traffic exchange obligations are not met"). Shape (b) is how an existing peer is moved to paying without relabelling the relationship.
- Payer = the side whose traffic imbalance costs the other side carriage; the seller's pitch is cost recovery ("similar cost burden", "balance transport costs"), not a toll. Buyers accept when price < their cheapest uncongested alternative route plus the quality gain (SLAs, dedicated capacity).
- Paid peering only commands above-transit prices when the seller can make the transit alternative worse (by not upgrading ports with transit carriers); otherwise transit price is the ceiling.
- For a team selling paid peering: the posted-policy world suggests stating an objective trigger (a ratio such as 2:1 measured on monthly 95th percentiles) and charging only the excess at a per-unit price clearly below the buyer's transit price, framed as sharing carriage cost. This mirrors the "pays for the excess over a multiple" structure that real ratio clauses use.

### Gaps
- No credible, current, published per-Mbps paid peering price was found; deals (Comcast–Netflix, Level 3–Comcast, Cogent–Level 3) are confidential. The $2 and $4/Mbps figures are anecdotal and from 2012–2014.
- The exact Deutsche Telekom price multiple over transit is asserted ("several times", "many multiples") but not quantified in the sources read.

## Q3. History and current level of IP transit prices; how they cap paid peering

### Takeaway
US transit fell from about $1,200/Mbps (1998) to $0.63 (2015) at roughly 30% a year, and
the best 100 GigE prices in competitive hubs were $0.05/Mbps/month in Q2 2025 and $0.03 in
Q2 2026. Because a content network can always reach an eyeball network's customers through
transit, the transit price sets the ceiling a rational buyer pays for paid peering, unless
the transit path into the eyeball network is congested.

### Cited Findings
- DrPeering US transit price series (per Mbps/month, minimum commit): 1998 $1,200; 1999 $800; 2000 $675; 2001 $400; 2002 $200; 2003 $120; 2004 $90; 2005 $75; 2006 $50; 2007 $25; 2008 $12; 2009 $9.00; 2010 $5.00; 2011 $3.25; 2012 $2.34; 2013 $1.57; 2014 $0.94; 2015 $0.63; average decline "about 30% per year" — [DrPeering, A Business Case for Peering](https://drpeering.net/white-papers/A-Business-Case-For-Peering.php) [P] (old data)
- 2006 NANOG transit survey (42 ASes): average $25/Mbps, max $95, min $10, average commit 1,440 Mbps — [Faratin et al., Table 1, source B. Norton](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P] (old)
- In 2014 the lowest transit Rayburn had seen was about $0.50/Mbps for very large volumes — [StreamingMediaBlog, Feb 2014](https://www.streamingmediablog.com/2014/02/heres-comcast-netflix-deal-structured-numbers.html) [N]. (Conflicts with DrPeering's $0.94 for 2014 only apparently: DrPeering quotes a minimum-commit price, Rayburn the lowest for multi-Tbps buyers.)
- Q2 2025: lowest 100 GigE $0.05/Mbps/month, lowest 10 GigE $0.07; 100 GigE fell 12% compounded annually Q2 2022–Q2 2025; 400 GigE $0.08–0.09/Mbps in key US/European cities — [TeleGeography blog, 2025](https://blog.telegeography.com/ip-transit-price-erosion-significant-regional-differences-remain) [S]
- Q2 2026: lowest 100 GigE **$0.03/Mbps/month** in the most competitive markets; 10 GigE $0.07; 400 GigE weighted median $0.08 in key US/European cities, 400G MRC about 3.5x 100G; 100 GigE down 17% compounded annually Q2 2023–Q2 2026 across tracked cities (London/New York/Singapore 11–13%; São Paulo 11% to Mumbai 35%); prices exclude local access and installation — [TeleGeography, 16 Sep 2026](https://resources.telegeography.com/ip-transit-price-erosion-significant-regional-differences-remain) [N]
- Asia Q2 2026 (100 GigE): Seoul $0.82/Mbps; Hong Kong, Tokyo, Singapore about $0.25–0.28 — [TeleGeography Asia pricing](https://resources.telegeography.com/ip-transit-pricing-trends-asia) [S]
- 2023: lowest 100 GigE transit in Europe $0.06/Mbps/month (TeleGeography, cited by Cloudflare) — [Cloudflare blog](https://blog.cloudflare.com/eu-network-usage-fees) [N]
- Peering vs transit break-even (DrPeering example, 10G port at a far exchange): $6,000 transport + $1,000 colo + $2,000 port + $8,000 amortised equipment = $17,000/month; at $5/Mbps transit, break-even is 3,400 Mbps; usable capacity assumed 70% of 10G — [DrPeering](https://drpeering.net/white-papers/A-Business-Case-For-Peering.php) [P] (2010-era prices)
- Falling transit prices "cap the incentives to negotiate more complex partial transit agreements since the relevant cost savings are smaller" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]

### Inferences
- Ceiling for a paid peering price = buyer's marginal transit price for the same Mbps (plus the value of better quality). Floor = seller's incremental cost of ports and carriage. At 2026 hub prices ($0.03–0.08/Mbps/month), the ceiling for well-connected buyers is very low; paid peering above it only sticks where the seller controls access to its customers.
- The price ceiling keeps falling 12–17% a year, so multi-year paid peering prices would need step-downs to stay below transit.

### Gaps
- No public 2025–2026 figure for median (not lowest) 100 GigE transit across all markets; TeleGeography full datasets are paywalled.
- Dan Rayburn's recent pricing reports were not located.

## Q4. Major depeering and paid-peering disputes and their resolution

### Takeaway
Nearly every big dispute follows the same script: one side (usually the receiver, or a
Tier-1 facing a low-cost carrier full of content) says the ratio is out of balance and
demands payment; the other refuses; disconnection or congested ports follow; customers
complain; the fight ends within days (2005, 2008) or years later (2010–2013, 2014) with a
**confidential, multi-year paid or conditioned agreement**. The payer has almost always
been the net sender.

### Cited Findings
**Cogent–Level 3 (October 2005)**
- Level 3 ended free exchange on 5/6 October 2005, saying Cogent sent far more traffic to Level 3 than it received — [Channel Futures](https://www.channelfutures.com/unified-communications/level-3-cogent-to-continue-exchanging-traffic) [S]; [Light Reading](https://www.lightreading.com/level-3-tweaks-cogent/d/d-id/618770) [S]
- Cogent offered single-homed Level 3 customers one year of free transit; peering was restored after about two days, initially until 9 November — [Converge Digest](https://convergedigest.com/level-3-issues-statement-concerning/) [S]
- About 28 October 2005 they signed a modified agreement with commitments on "characteristics and volume of traffic to be exchanged" and reportedly payments if traffic exchange obligations were not met; terms confidential — [Light Reading, "Level 3, Cogent Kiss & Peer Up"](https://www.lightreading.com/level-3-cogent-kiss-and-peer-up/d/d-id/619556) [S]

**Cogent–TeliaSonera (March 2008)** — listed as a depeering on 14 March 2008 (GigaOM) — [Wikipedia: Peering](https://en.wikipedia.org/wiki/Peering) [P]; cause and resolution not retrieved.

**Sprint–Cogent (October–November 2008)**
- Sprint said the parties entered "a commercial trial agreement" in 2006; a three-month trial showed Cogent did not meet the agreed minimum traffic exchange criteria, so SFI was not established; Cogent "refused to pay Sprint to stay connected" — [Data Center Knowledge, 31 Oct 2008](https://www.datacenterknowledge.com/archives/2008/10/31/peering-dispute-between-cogent-sprint/) [S]; [InfoWorld](https://www.infoworld.com/article/2175162/sprint-reconnects-cogent-but-differences-are-unresolved-2.html) [S]
- Sprint disconnected on 30 October 2008 (Cogent's date; GigaOM said 31 October), reconnected the following Sunday, called it temporary; Cogent claimed a contractual SFI obligation and the two were in litigation — [InfoWorld](https://www.infoworld.com/article/2175162/sprint-reconnects-cogent-but-differences-are-unresolved-2.html) [S]; [GigaOM via om.co](https://om.co/gigaom/cogent-sprint-un-peer-may-cause-web-slowdown/) [S]. Litigation outcome not found.

**Level 3–Comcast (November 2010 – July 2013)**
- After Level 3 won Netflix CDN business, it asked for 27–30 new ports; Comcast gave six free and offered 20 more under a "commercial wholesale arrangement", which Level 3 signed "under protest". Pre-dispute ratio "about 2:1" (Comcast receiving more), projected "about 5:1" with the CDN traffic. Comcast called it "a good old-fashioned commercial peering dispute" — [Comcast letter to FCC, 30 Nov 2010](https://corporate.comcast.com/comcast-voices/comcasts-letter-to-fcc-on-level-3) [P]
- Resolved mid-July 2013 by "a new multi-year, bilateral interconnection agreement" adding capacity, "on mutually satisfactory terms"; financial terms not disclosed — [Fierce Network](https://www.fierce-network.com/telecom/level-3-comcast-call-truce-peering-fight) [S]; [Channel Futures](https://www.channelfutures.com/unified-communications/level-3-comcast-announce-end-to-netflix-toll-dispute-in-very-short-statement) [S]; [Telecompetitor](https://www.telecompetitor.com/behind-the-level-3-comcast-peering-settlement/) [S]

**Comcast–Netflix (February 2014)**
- Announced 23 February 2014 as a "multiyear interconnection agreement"; terms undisclosed; WSJ reported Netflix pays Comcast; Netflix connects at third-party data centres, not inside Comcast; Netflix's prior primary route via Cogent was congested — [PCWorld](https://www.pcworld.com/article/2100600/comcast-netflix-reach-interconnection-deal.html) [N]; [Engadget](https://www.engadget.com/2014/02/23/netflix-to-pay-comcast-for-better-connection-and-speed/) [S]
- Structure per Rayburn: direct cross-connects at about 10 of Comcast's 18 locations, "300+ 10GigE ports", 95/5 per-Mbps pricing, SLAs, no last-mile prioritisation. His estimate: ~3 Tbps of Netflix traffic; at ~$0.50/Mbps that is ~$1.5M/month; Comcast said all interconnect deals were under 0.1% of 2013 revenue; a Wedbush estimate of up to $0.01/GB ($25–50M/yr) he called methodologically wrong — [StreamingMediaBlog](https://www.streamingmediablog.com/2014/02/heres-comcast-netflix-deal-structured-numbers.html) [N]; [Fortune, 24 Feb 2014](https://fortune.com/2014/02/24/inside-the-netflix-comcast-deal/) [S]

**Cogent–Hurricane Electric (IPv6, 2009 – at least 2017)**
- Surfaced October 2009 as a "broken IPv6 Internet"; the two peer on IPv4 but not IPv6 — [Data Center Knowledge, 22 Oct 2009](https://www.datacenterknowledge.com/archives/2009/10/22/peering-disputes-migrate-to-ipv6) [S]
- In 2016, NANOG posters said HE refuses to buy IPv6 transit and Cogent refuses to peer, so no IPv6 path exists between them — [NANOG, Jan 2016](https://mailman.nanog.org/pipermail/nanog/2016-January/083728.html) [S]. Current (2026) status not found.

**Deutsche Telekom disputes**
- Cogent sued DT in 2015 accusing it of refusing to add port capacity — [Cloudflare blog](https://blog.cloudflare.com/eu-network-usage-fees) [N]
- Meta paid DT a bandwidth-based fee of about €5.8M/year, reportedly sought a 40% discount, then stopped paying and claimed SFI; DT sued in December 2022. In May 2024 the Cologne Regional Court ordered Meta to pay about €20M, holding Meta implicitly accepted DT's new terms by continuing to send traffic, and rejected Meta's abuse-of-dominance counterclaim — [MLex](https://www.mlex.com/mlex/articles/2166642) [S]; [Strand Consult](https://strandconsult.dk/court-case-deutsche-telekom-vs-meta-should-big-tech-pay-for-the-massive-traffic-they-send-to-broadband-networks/) [S]
- September 2024: Meta ended direct peering with DT and moved to third-party transit — [TechCrunch, 25 Sep 2024](https://techcrunch.com/2024/09/25/after-losing-a-peering-lawsuit-in-germany-meta-says-its-never-getting-back-together-with-deutsche-telekom) [S]; [DCD](https://www.datacenterdynamics.com/en/news/deutsche-telekom-slams-meta-as-direct-peering-agreement-ends/) [S]
- May 2025: epicenter.works, GFF, vzbv and Prof. Barbara van Schewick complained to the Bundesnetzagentur that DT creates "artificial bottlenecks" at its network edge to charge content providers; they cite a December 2024 BEREC report flagging such practices as potential net neutrality violations, and a December 2024 Swiss ComCom ruling rejecting "double-dipping"; no decision reported — [epicenter.works](https://epicenter.works/en/content/no-two-tier-internet-complaint-against-deutsche-telekom) [N]; [Stanford CIS](https://cyberlaw.stanford.edu/blog/2025/05/no-two-tier-internet-coalition-files-complaint-against-deutsche-telekom) [S]

**Other listed depeerings**: BBN–Exodus; PSINet–Cable & Wireless (2001); AOL–Cogent (2002); France Telecom–Cogent (2005); Level 3–XO (ended with SFI agreement, 2013); SFR–OVH (2011); Free–YouTube (2013). Listed reasons: refusal to pay settlement, ratio concerns, "pointing default", politics — [Wikipedia: Peering](https://en.wikipedia.org/wiki/Peering) [P]

### Inferences
- Pattern: the low-cost carrier (Cogent) is repeatedly the target because it carries content-heavy outbound traffic at low prices; the receiver's leverage is that the sender's customers suffer first.
- Resolutions almost never reveal price; they add ratio/volume commitments with penalty payments (2005) or a paid capacity agreement (2013, 2014). Short disconnections (2 to 3 days) were enough to force talks.
- Courts have upheld "you kept sending after new terms, so you accepted them" (DT–Meta 2024), but regulators in Europe are increasingly hostile to receivers charging for requested traffic (BEREC 2024, ComCom 2024).

### Gaps
- Not retrieved: Verizon–Netflix (April 2014) and AT&T–Netflix (2014) deals; Korea "sending party network pays" (SK Broadband–Netflix); outcome of Meta's appeal; Cogent–Telia 2008 resolution; Sprint–Cogent litigation outcome.

## Q5. Contract length, renewal and termination in peering and paid peering

### Takeaway
Most peering is a handshake with no term at all; written SFI agreements run one year and
auto-renew, with termination on 30–90 days' notice or immediately for policy violation.
Paid interconnection deals in the big disputes were "multi-year". Traditional peering
contracts lacked financial penalties; the only real remedy was disconnection, which is
why ratio clauses with pre-agreed payments emerged.

### Cited Findings
- PCH 2016: 1,935,822 agreements from 10,794 networks in 148 countries; only 1,347 (**0.07%**) were written, down from 0.49% in 2011; 99.93% were handshakes on common terms (customer routes only, BGP4, duty of care). Interviewees expected written contracts to keep declining as they expire without renewal — [PCH 2016 Survey](https://www.pch.net/resources/Papers/peering-survey/PCH-Peering-Survey-2016/PCH-Peering-Survey-2016.pdf) [P] (2016 data)
- Comcast SFI: may start with a **90-day trial**; agreement "will auto-renew every year for one-year terms" and is always subject to the current policy; Comcast may terminate on written notice for policy violation and "at will" for peers not meeting criteria, subject to agreed notice periods; rejected applicants may reapply every 6 months — [Comcast SFI Policy 2026](https://assets.xfinity.com/assets/dotcom/learn/Images/FEDCM-MIG/Batch-1/peering/Comcast%20SFI%20Policy%20-%202026%20Revision.pdf) [P]
- Verizon: requirements must "continue to be met"; review within 30 days of a change of control; one request per quarter — [Verizon](https://www.verizon.com/business/terms/peering/) [P]
- Sample written agreements: an early bilateral peering agreement has a one-year initial term and 90 days' written notice to terminate — [DrPeering-hosted bilateral interconnect agreement](https://drpeering.net/white-papers/Peering-Policies/BLPA/peering_agreement.htm) [S]; a 1998 interconnection agreement: one-year term, then 30 days' notice for convenience — [Law Insider](https://lawinsider.com/contracts/7AdyIYJDo2r) [S]; Pacific Wave 2014 template: auto-renews for one-year terms, 60 days' notice after the initial term — [PacWave template](https://assets.cenic.org/pacific-wave/Maps/Agreement_PacWave_2014_Template_international_sample.pdf) [S]; some open policies allow termination "for any reason with 30 days written notice" — [DrPeering, Study of 28 Peering Policies](https://drpeering.net/white-papers/Peering-Policies/StudyOf28/Suspended-Terminated-Peering-Policy-Clause.html) [S]
- "Peering agreements seldom have any provisions that are enforceable by any means other than termination"; because traditional peering had no payments, it had no financial penalty clauses; de-peering is "a game of 'chicken'" — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]
- Trials as a ratchet: Sprint–Cogent began as a 2006 "commercial trial agreement"; failing the trial's traffic criteria was Sprint's basis for demanding payment — [Data Center Knowledge](https://www.datacenterknowledge.com/archives/2008/10/31/peering-dispute-between-cogent-sprint/) [S]
- Paid deals: Level 3–Comcast (2013) "multi-year, bilateral" covering expansion during the term — [Fierce Network](https://www.fierce-network.com/telecom/level-3-comcast-call-truce-peering-fight) [S]; Comcast–Netflix (2014) "multi-year", likely with sliding-scale terms — [StreamingMediaBlog](https://www.streamingmediablog.com/2014/02/heres-comcast-netflix-deal-structured-numbers.html) [N]
- Transit contracts carry a committed rate (CIR), a 95th-percentile overage rate, and SLAs on repair and performance — [Faratin et al.](https://people.csail.mit.edu/awberger/papers/complexityInterconnection_extendedVersion_TPRC_2007.pdf) [P]

### Inferences
- Common pattern: short trial, then one-year auto-renewing term, exit on 30–90 days' notice, continuing compliance with a policy the bigger party may change. Auto-renewal plus "subject to current policy" lets the bigger party tighten terms at each renewal without renegotiating.
- Paid arrangements are longer (multi-year) because the buyer wants price and capacity certainty; with transit prices falling 12–17% a year, a long fixed price favours the seller unless it steps down.
- An "accepted by continued use" clause (DT–Meta) is how a seller turns an expiring free agreement into a paid one without the buyer signing anew.

### Gaps
- No published full paid peering contract was found; typical paid peering terms (commit level, notice, price review clauses) are inferred from transit contracts and dispute reporting, not documented directly.
