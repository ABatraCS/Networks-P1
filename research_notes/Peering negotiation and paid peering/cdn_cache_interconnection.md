# CDN and content-cache interconnection with access networks: who pays whom

Research date: 2026-11-18. Public web sources only. Older material is flagged with its year. Where a figure comes only from a search-result summary and not from a page I read, it says so.

## 1. How do embedded cache programmes work commercially (Netflix Open Connect, Google Global Cache, Akamai AANP, Meta FNA)? Who pays for hardware, space, power and transport, and why do ISPs accept them for free?

### Takeaway
All four programmes split costs the same way. The content provider supplies and runs the cache hardware at no charge. The ISP supplies rack space, power and the network connection, including the uplink the cache uses to fill itself, also at no charge. Neither side pays the other: the ISP saves transit and gets better performance, and the content provider gets cheap, high-quality delivery. A large ISP with bargaining power can refuse the free cache and hold out for cash. SK Broadband did this in Korea.

### Cited Findings
- **Netflix Open Connect (current page):** embedded OCAs "are provided to qualifying ISP partners at no charge". They "require a small amount of data center rack space, power, and connectivity", which the ISP provides. The page gives no numeric eligibility threshold, only "substantial Netflix traffic destined to your ISP customers", and says embedded OCAs "are not always deployed, depending on your traffic levels, data center limitations, or other factors". — [Netflix Open Connect](https://openconnect.netflix.com/en/)
- Open Connect's stated aims are "minimizing the delivery of traffic that is served over a transit provider" and helping ISPs "avoid both the cost and congestion that is associated with transit". Netflix says it partners with "over a thousand ISPs" and peers from "60+ global data centers". — [Netflix Open Connect](https://openconnect.netflix.com/en/)
- Netflix's overview PDF describes the same split: OCAs free of charge to qualifying ISPs. — [Open Connect Overview PDF](https://openconnect.netflix.com/Open-Connect-Overview.pdf); [APNIC blog, 2018](https://blog.apnic.net/2018/06/20/netflix-content-distribution-through-open-connect/) puts it as Netflix paying for server hardware and the ISP paying for power, space and connectivity.
- The minimum traffic needed for an embedded OCA is unclear. A Wikipedia-mirror page says 5 Gbit/s of peak Netflix traffic, and a 2026 CDN-vendor blog says "low single-digit Gbps". Both are low-quality sources and they disagree. — [Wikiwand mirror](https://www.wikiwand.com/en/articles/Open_Connect); [BlazingCDN blog](https://blog.blazingcdn.com/en-us/see-netflix-open-connect-explore-how-content-reaches-isps-globally)
- In the SK Broadband litigation, Netflix said Open Connect can cut its traffic on an ISP's network by at least 95%. — [Asiae, Jul 2021](https://www.asiae.co.kr/en/article/2021071610224626530); [The Diplomat, Aug 2021](https://thediplomat.com/2021/08/netflix-and-sk-broadband-battle-over-who-pays-in-south-korea) (attribution taken from search-result summaries)
- **Google Global Cache (GGC):** "Google provides the GGC hardware." The ISP provides rack space, power, a keyboard and monitor, and a network connection, and Google runs the cache remotely after setup. "Typically between 70-90% of cacheable traffic can be served from GGC", with hit rates varying by network. The visible page states no fee. — [Google, Introduction to GGC](https://support.google.com/interconnect/answer/9058809)
- **Akamai Accelerated Network Partner (AANP):** Akamai's FAQ (2021) says the programme runs at no cost to the partner. Akamai supplies and manages the servers ("clusters") and CDN capacity, and the programme is pitched as a way to "minimize transit and other costs". Akamai also keeps an open peering policy at IXPs. — [Akamai AANP FAQ, 2021](https://akamai.com/content/dam/site/en/documents/akamai/2021/akamai-accelerated-network-partner-aanp-faq.pdf); [Akamai network partnerships](https://www.akamai.com/why-akamai/network-operator/akamai-network-partnerships)
- **Meta Network Appliance (MNA, formerly FNA):**
  - Meta ships a kit of a switch and servers. The ISP racks and cables it and supplies the optics on its own side. Meta supplies transceivers only for the MNA.
  - The cluster needs internet connectivity, which the ISP provides, to download content before BGP comes up.
  - The appliance advertises no routes. The ISP announces only its customer prefixes, so the cache serves only that ISP's users.
  - Sources are Scribd copies of roughly 2021 install guides (low quality, possibly out of date). Meta's partner portal, which holds power and space specifications, is not public. — [Scribd: Meta CGNAT Bypass Support](https://www.scribd.com/document/704718730/Meta-CGNAT-Bypass-Support); [Scribd: Quick Start Arista Switch](https://www.scribd.com/document/635554059/Quick-Start-Arista-Switch)
- **A counterexample, where the free cache was refused:** SK Broadband rejected Netflix's offer of free Open Connect installation and support and demanded money. The Seoul court listed OCA installation as one possible form of "consideration", alongside cash, exclusivity and shared facility costs. — [Asiae, Jul 2021](https://www.asiae.co.kr/en/article/2021071610224626530); [Chambers](https://chambers.com/articles/korean-court-ruling-over-a-network-usage-fee-dispute-between-netflix-and-sk-broadband)
- Netflix argued in Korea that in Japan it pays only for the services needed to run its OCAs, not for network use. — [Asiae, Jul 2021](https://www.asiae.co.kr/en/article/2021071610224626530) (from a search-result summary)

### Inferences
- The norm is that **no money changes hands in either direction**. Each side pays its own part in kind (hardware and operations against space, power and connectivity), and the deal holds because both sides save money. The ISP saves transit and the content provider saves delivery cost.
- The ISP pays for cache fill indirectly, because GGC, Meta and Open Connect all use the ISP's own connectivity to fill. If that connectivity is transit, the ISP pays the transit bill for fill. The documentation implies this but does not say it.
- An embedded cache is restricted to the host ISP's own customers: Meta's MNA serves only prefixes the ISP announces. One embedded cache serving several unrelated networks is not the standard model. Section 2 covers the IXP-hosted version.
- Whether the free cache is accepted depends on bargaining power. Small and mid-size ISPs take it. Large ISPs that control access to many subscribers have refused it, or accepted it only alongside payment (Section 3).

### Gaps
- Netflix's current eligibility threshold for an embedded OCA in Gbps: not found on the official page.
- Akamai's and Meta's current eligibility criteria and power and space specifications: these sit behind partner portals.
- No public source gives the dollar value ISPs save per cache, apart from Google's 70–90% hit-rate range and Netflix's ≥95% claim.

## 2. How are shared caches or CDN nodes at internet exchange points offered to members, and are members charged?

### Takeaway
At IXPs, CDNs mostly peer settlement-free with any member. Netflix "openly peers" at mutually present IXPs, and Akamai has an open peering policy. In developing regions, IXPs have hosted Google and Akamai caches as a shared member benefit, and these caches drew in new members. I found **no documented case of an IXP or cache host charging members a per-Mb or access fee for cached content**. The one money flow I found runs the other way: in Rwanda, IXP members jointly covered the **international transit cost of filling** a hosted Akamai cache. Since 2025, Google has been pulling back from IXP peering and pushing receivers toward private links at their own cost.

### Cited Findings
- Netflix: "We openly peer with any network at IXP locations where we are mutually present". Settlement-free interconnection (SFI) is a named part of Open Connect, and "Peering alone can be beneficial." — [Netflix Open Connect](https://openconnect.netflix.com/en/)
- Akamai runs open peering at IXPs alongside its embedded AANP programme. — [Akamai network partnerships](https://www.akamai.com/why-akamai/network-operator/akamai-network-partnerships)
- **AfPIF 2015 report (2015; I read the PDF text):**
  - The Rwanda IXP "shared how they started and were able to grow the membership and capacity, by sharing the Akamai and Google global cache at their IXP."
  - Akamai said it was "open to peering at either IXPs or ISP networks, but the main challenge was the cost of international transit, which Akamai leaves to the internal community to decide."
  - "Rwanda, which is running Akamai at the IXP shared its experience; how local peers worked together to sort out the issue of international transit and the increase in capacity at the IXP. The capacity increased from peak of 500Mbps to 1.2Gbps."
  - "CDNs look for high traffic volumes in order to justify the business case."
  - Gambia's Serekunda IXP, with seven peers, was "in discussions with Google and Akamai to host their caches."
  - [AfPIF 2015 Report (Internet Society)](https://www.afpif.org/wp-content/uploads/2017/09/AfPIF_Report_2015_Maputo_1_0.pdf)
- A search-result summary says Rwanda's local peers "reached a commercial agreement that lowered their per megabit cost for Akamai content to help cover the transit cost of the cache". I could not verify this wording in the PDF text I read. The PDF says only that peers "worked together to sort out the issue of international transit". — [ISOC AfPIF 2015 Day 3 summary](https://www.internetsociety.org/blog/2015/08/afpif-2015-day-3-summary/) (unverified)
- At Nigeria's IXPN, a board member said a hosted Google cache drove up the content at the exchange, and universities peered to reach it (older material). — [Computerwoche: Google cache servers drive interconnection in Africa](https://www.computerwoche.de/a/google-cache-servers-drive-interconnection-in-africa,2492971,2)
- NAPAfrica, South Africa's largest IXP, hosts Netflix Open Connect servers in Cape Town and Durban. This comes from a search-result summary that likely cites TechCentral. — [TechCentral](https://techcentral.co.za/?p=254906) (not read in full)
- Internet Society's 2020 update on Kenya's KIXP and Nigeria's IXPN lists Akamai, AWS, Cloudflare, Facebook, Google Global Cache, Google Edge, Microsoft and Netflix in the peering ecosystem. It notes that benefits were limited by the small amount of locally hosted content. — [ISOC, Anchoring the African Internet Ecosystem, 2020](https://cfdev.internetsociety.org/wp-content/uploads/2020/06/Anchoring-the-African-Internet-Ecosystem-Lessons-from-Kenya-and-Nigeria.pdf)
- **Google's retreat from IXPs (2025):**
  - NANOG operators report that Google no longer accepts new peering requests at IXPs. Networks below Google's PNI threshold (reported as ≥10G of Google traffic, with 100G PNIs preferred) are served over indirect paths.
  - At MICE (Minnesota IX), Google proposed "remote direct peering at member's cost".
  - These are operator reports from mailing lists. — [NANOG thread, Sep 2025](https://lists.nanog.org/archives/list/nanog@lists.nanog.org/thread/77ZSJJ65QQMALALSFHXJD7WAPFA6P2F4); [Anurag Bhatia, Jul 2025](https://anuragbhatia.com/post/2025/07/change-in-googles-peering-policy/); [MICE-discuss](https://lists.micemn.net/hyperkitty/list/mice-discuss@lists.micemn.net/thread/EEYV6Q2X2OZP6RF67VOS6675VPCLY577)
- **A cache in one network serving its neighbours, with money flowing (Korea, 2016–2019):**
  - Facebook's cache sat in KT's network and reached SK and LG users over the ISPs' mutual peering.
  - Under Korea's 2016 sender-pays rule, KT "received large bills from the other two Tier-1 ISPs for Facebook traffic sent from the cache in KT's network."
  - KT then tried to charge Facebook. Talks failed, and Facebook disabled the cache and routed users overseas. For SK users, "the latency for connecting to Facebook more than quadrupled."
  - The regulator (KCC) fined Facebook US$328,000. Seoul's Administrative Court overturned the fine in August 2019, holding that a content provider may freely redirect routes.
  - [Internet Society, Sep 2022](https://cfdev.internetsociety.org/blog/2022/09/sender-pays-what-lessons-european-policy-makers-should-take-from-south-korea/)

### Inferences
- The standard offer at an IXP is **free peering with the cache**. Members pay only their normal IXP port and membership costs. Content providers place caches at IXPs to reach many small networks at once, so charging those networks would undercut the reason for being there.
- The documented cost-sharing precedent (Rwanda/Akamai) is **cost recovery for cache fill (international transit)**. It was shared among members who all gained from the cache and were relieved of their own transit for that content. It was not a margin on delivered content. A charge framed as "share the fill and transit cost" has precedent. A charge framed as "pay per Mb for content you receive" does not.
- The Korea KT case shows the risk in a cache that serves neighbours. If the rules or contracts make the **host** pay for traffic the cache sends to neighbours, the host tries to pass the cost on. When that fails, the cache is withdrawn and everyone's performance falls, including the neighbours who refused to pay.
- Google's 2025 move suggests that large content providers with enough leverage are shifting interconnection cost onto receivers: remote peering "at member's cost", or transit. That is a receiver-pays pattern in practice, and it works only because the sender holds content the receivers' customers demand.

### Gaps
- I found no published IXP fee schedule that charges members for access to a hosted cache, nor any evidence that one exists. My searches did not reach Euro-IX surveys or IXP tariff pages.
- The exact Rwanda (RINEX) cost-sharing terms (per-Mb price, split) are not in the primary text I could read.
- Whether Netflix or Google pay IXPs for colocation of IXP-hosted caches, or IXPs host them free: not found.

## 3. When content traffic is highly asymmetric, which side has historically paid: the content sender or the access-network receiver? Comcast–Netflix 2014, Verizon/AT&T–Netflix, SK Broadband v. Netflix, Deutsche Telekom v. Meta.

### Takeaway
In every major dispute where an access network with many subscribers held out, the **content sender ended up paying the receiver**:

- **US, 2014:** Netflix paid Comcast, Verizon and AT&T for direct interconnection.
- **Korea, 2023:** Netflix settled with SK Broadband, reportedly with compensation and a bundling deal.
- **Germany, 2024 and 2026:** courts ordered Meta to pay Deutsche Telekom about €20M, then about €30M on appeal.

In each case the receiver's leverage came from **congesting or refusing to upgrade the direct path** while the sender's users suffered. Senders refused per-Mb "network usage fees" in principle, offered free caches instead, and called the payment double billing. Courts and settlements still produced payments. Where the sender could credibly walk away (Facebook in Korea, Meta to transit in Germany), it did.

### Cited Findings
- **Comcast–Netflix (Feb 2014):**
  - Before the deal, Netflix reached Comcast through transit providers including Cogent and Level 3. Congestion on Cogent's and Level 3's routes into Comcast "steadily increased" through 2013 and degraded Netflix streaming.
  - Cogent's CEO said "Comcast refused to continue to augment capacity at our interconnection points as it had done for years prior."
  - Netflix and Comcast agreed a multi-year direct interconnection deal with undisclosed terms and "no preferential network treatment". Viewing quality returned to HD within a week.
  - Princeton's CITP describes it as paid peering, not paid prioritisation, and notes that several theories about where congestion occurred are disputed.
  - [Princeton CITP, Mar 2015](https://blog.citp.princeton.edu/2015/03/25/why-your-netflix-traffic-is-slow-and-why-the-open-internet-order-wont-necessarily-make-it-faster); [CITP: Where is congestion occurring?, Apr 2015](https://blog.citp.princeton.edu/2015/04/02/where-is-internet-congestion-occurring/)
- **Netflix's arguments (Mar 2014):**
  - Reed Hastings called for "strong net neutrality" to stop ISPs charging "increasingly expensive fees" for adequate performance.
  - He said Netflix pays for interconnection, not priority, and that "in the near term we will in cases pay the toll to the powerful ISPs to protect our consumer experience."
  - He pointed to bundling and switching costs, which mean users cannot easily leave their ISP.
  - [TechCrunch, 20 Mar 2014](https://techcrunch.com/2014/03/20/netflix-blasts-isps-calls-for-strong-net-neutrality-and-explains-why-it-pays-comcast); [Advanced Television, Mar 2014](https://www.advanced-television.com/2014/03/21/netflixs-hastings-call-for-stronger-net-neutrality/)
- **Comcast's arguments (2014):** Open Internet rules "never were designed to deal with peering and Internet interconnection". Providers like Netflix "have always paid for interconnection" and have had options to ensure performance. Comcast called the deal "an amicable, market-based solution". — [TechCrunch, 20 Mar 2014](https://techcrunch.com/2014/03/20/netflix-blasts-isps-calls-for-strong-net-neutrality-and-explains-why-it-pays-comcast)
- **Verizon (Apr 2014):** Netflix confirmed a paid interconnect agreement with Verizon. Terms were not disclosed. — [Home Media Magazine](https://www.homemediamagazine.com/streaming/netflix-verizon-ink-isp-agreement-33089)
- Separately, Verizon pressed Cogent to drop settlement-free peering and pay, arguing that it accepted far more traffic from Cogent than it sent, because of Netflix. Cogent refused. — [PCWorld, 2014](https://www.pcworld.com/article/2153000/comcast-deal-gives-it-market-power-on-internet-backbone-critic-says.html) (from a search-result summary)
- **AT&T (agreed May, announced 30 Jul 2014):** Netflix agreed to pay AT&T for additional interconnection capacity, amount undisclosed. Reuters called it the third such deal, after Comcast (February) and Verizon (April). — [Telecoms.com](https://www.telecoms.com/streaming-svod/netflix-paying-at-t-for-interconnect); [Advanced Television, 30 Jul 2014](https://www.advanced-television.com/2014/07/30/netflx-pays-for-att-fast-lane/); [SiliconANGLE, 31 Jul 2014](https://siliconangle.com/2014/07/31/on-backdrop-of-net-neutrality-debate-netflix-taps-att-for-faster-streaming/)
- **SK Broadband v. Netflix (Korea):**
  - **Timeline:**
    - In November 2019, SK Broadband asked the KCC to make Netflix pay a network usage fee.
    - In April 2020, Netflix sued for a declaration that it owed nothing.
    - On 25 June 2021, the Seoul Central District Court ruled for SK Broadband.
    - Netflix appealed in July 2021, and SK Broadband countersued for the fee amount.
    - On 18 September 2023, the parties settled. Both withdrew their suits and announced a partnership in which SK Telecom bundles Netflix's ad tier from the first half of 2024.
    - Terms are undisclosed, but reports say SK Broadband "is expected to receive compensation equivalent to network usage fees".
    - [KED Global, Sep 2023](https://amp.kedglobal.com/newsView/ked202309180015); [Asiae, Sep 2023](https://www.asiae.co.kr/en/article/2023091810044797982); [NextTV](https://nexttv.com/news/netflix-settles-network-usage-dispute-with-koreas-sk-broadband)
  - **Traffic:** Netflix traffic on SK Broadband reportedly rose from 50 Gbps (May 2018) to 1,200 Gbps (Sep 2021). — reported in settlement coverage ([Benton](https://www.benton.org/headlines/dispute-between-netflix-and-sk-broadband-south-korea-who-should-pay-network-usage-fees); figure from a search-result summary)
  - **Court reasoning (2021):**
    - Netflix "is at least receiving network services, including management of the network quality, at a cost", so it is reasonable for it to pay.
    - The duty is to pay for "connectivity".
    - The scope, method and form were left to negotiation, with cash, exclusivity, OCA installation or shared facility costs all possible.
    - [Korea JoongAng Daily, Jun 2021](https://www.koreajoongangdaily.com/business/seoul-court-dismisses-netflix-attempt-to-avoid-network-fees/10693814); [Chambers](https://chambers.com/articles/korean-court-ruling-over-a-network-usage-fee-dispute-between-netflix-and-sk-broadband); [KED Global, Jun 2021](https://amp.kedglobal.com/newsAmp/ked202106250013)
  - **Netflix's arguments:**
    - Subscribers already pay their ISP for access, so a fee would be **double billing**.
    - There is no legal basis for the fee, and it breaches net neutrality.
    - Netflix offered free OCAs, which SK Broadband refused.
    - Netflix said OCAs cut its traffic by at least 95%.
    - [Asiae, Jul 2021](https://www.asiae.co.kr/en/article/2021071610224626530); [The Diplomat, Aug 2021](https://thediplomat.com/2021/08/netflix-and-sk-broadband-battle-over-who-pays-in-south-korea)
- **Korean legislation context:** the 2020 "Netflix Law" (an amendment to the Telecommunications Business Act) imposes service-stability duties on content providers above 1% of total traffic and 1 million daily users. — [Internet Society, Sep 2022](https://cfdev.internetsociety.org/blog/2022/09/sender-pays-what-lessons-european-policy-makers-should-take-from-south-korea/)
- **Deutsche Telekom v. Meta (Germany):**
  - **First instance:** in May 2024 the Cologne Regional Court ordered Meta to pay about €20M. It held that Meta implicitly accepted DT's new paid terms by continuing to send traffic after DT announced them. It said it was irrelevant "whether the interconnection constitutes 'peering' and not 'transit' from a technical point of view". The court did not set a "fair" price. — [Telekom press release, May 2024](https://www.telekom.com/en/newsroom/latest-updates/news/2024/5/cologne-regional-court-rules); [Strand Consult](https://strandconsult.dk/court-case-deutsche-telekom-vs-meta-should-big-tech-pay-for-the-massive-traffic-they-send-to-broadband-networks/)
  - **Meta's response:** Meta ended direct peering with DT in August 2024 and now reaches DT users through transit partners. It called DT's fees "unprecedented and unacceptable" and says it has settlement-free peering with thousands of operators. — [DCD](https://www.datacenterdynamics.com/en/news/deutsche-telekom-slams-meta-as-direct-peering-agreement-ends/); [heise](https://heise.de/-9953249); [Telecoms.com](https://telecoms.com/digital-ecosystem/fair-share-debate-boils-over-between-deutsche-telekom-and-meta)
  - **Appeal:**
    - On 10 Feb 2026 the Düsseldorf Higher Regional Court (case VI-6 U 3/24 [Kart]) upheld the ruling and awarded about €30M, for March 2021 to August 2024 including DT's cross-appeal of about €10M.
    - It treated the case as a contract question, reading Meta subsidiary Edge Network's continued use of the interconnection points as acceptance of DT's written offer.
    - It found Edge "could have stopped sending data to Telekom and sent it via competitors."
    - It refused a further appeal (Revision), though Edge may contest that refusal at the Federal Court of Justice (BGH). I found no report on whether Edge has done so.
    - Meta says it is "reviewing its legal options".
    - [Steptoe](https://www.steptoe.com/en/news-publications/stepahead-antitrust-and-competition-insights/what-is-a-fair-share-of-cost-between-network-operators-and-peering-partners.html); [cash.ch / dpa](https://www.cash.ch/news/top-news/meta-muss-deutscher-telekom-30-millionen-euro-zahlen-907391); [Horizont](https://www.horizont.net/tech/nachrichten/urteil-meta-muss-telekom-30-millionen-euro-zahlen-233128); [BrandSpur, 12 Feb 2026](https://brandspurng.com/2026/02/12/german-court-orders-meta-unit-to-pay-deutsche-telekom-e30-million-over-network-services-dispute/)
- **Korea, Facebook/KT (2016–2019):** the sender (Facebook) refused KT's demand to pay for cache traffic, withdrew the cache, and won in court in August 2019. — [Internet Society, Sep 2022](https://cfdev.internetsociety.org/blog/2022/09/sender-pays-what-lessons-european-policy-makers-should-take-from-south-korea/)

### Inferences
- Historically the **sender paid the receiver** when the receiver was a large access network that controlled the last mile to many users and was willing to let direct-path quality degrade. The payments were for **direct interconnection capacity** (paid peering or "connectivity"), never framed as a per-Mb charge for content.
- Receivers won because the sender's customers were captive to the receiver, which is the switching-cost argument Hastings made. Senders won, or avoided paying, when they had a credible alternative path (overseas caches, transit) and were willing to accept worse performance. Facebook in 2019 and Meta from 2024 both took that route.
- German law adds a narrow lesson: continuing to send traffic after the other side announces paid terms can be read as accepting them. The sender's ability to reroute through competitors defeated its abuse-of-dominance defence.
- **For a cache owner who wants receivers to pay**, the historical pattern runs against them: receivers of content have essentially never paid the content side per Mb. The closest cases are cost-sharing of fill transit (Section 2) and receivers buying transit or remote ports to reach a content network that refuses to peer locally (Google 2025). Both rely on the receivers' alternative being worse, meaning more expensive transit or worse performance.

### Gaps
- Actual prices in the Comcast, Verizon, AT&T, SK Broadband and DT–Meta arrangements: all undisclosed. DT–Meta gives only the total (about €30M over about 3.5 years).
- A primary-source account of whether Comcast refused embedded OCAs before 2014: not confirmed in sources read here.
- The Comcast–Netflix traffic ratio and Comcast's peering-ratio policy: not found.
- Whether Edge or Meta filed a complaint with the BGH after February 2026: not found.

## 4. What is the state of the EU "fair share" / network fee debate through 2026 (BEREC opinions, European Commission consultation and Digital Networks Act), and what does it say about who should pay?

### Takeaway
BEREC has consistently found no evidence of free-riding and no case for direct payments from content providers to ISPs (2022), and no need to regulate IP interconnection (December 2024). The Commission's 2023 consultation drew broad opposition. Its **Digital Networks Act proposal (21 January 2026) leaves out a mandatory network fee** and offers only a **voluntary conciliation** mechanism. In Parliament, the lead rapporteur's report (Kobosko, ITRE, presented 10 November 2026) would add a "significant traffic provider" category (≥2% of EU peak traffic) with an obligation to negotiate and **binding regulator decisions** if talks fail. Critics call that network fees by another name. The outcome is open as of November 2026.

### Cited Findings
- **BEREC preliminary assessment, BoR (22) 137 (7 Oct 2022):**
  - "no evidence that such [a compensation] mechanism is justified given the current state of the market".
  - No evidence of free-riding by large content providers.
  - Connectivity costs "are typically covered by ISPs' customers".
  - Content providers invest heavily in infrastructure such as CDNs and caches, and content providers and ISPs are mutually dependent.
  - A sending-party-network-pays model would need regulatory oversight and possibly intervention. BEREC reached similar conclusions in 2012 (the ITU WCIT context).
  - [BEREC BoR (22) 137](https://www.berec.europa.eu/system/files/2022-10/BEREC%20BoR%20%2822%29%20137%20BEREC_preliminary-assessment-payments-CAPs-to-ISPs_0.pdf); [BEREC opinion page](https://www.berec.europa.eu/en/document-categories/berec/opinions/berec-preliminary-assessment-of-the-underlying-assumptions-of-payments-from-large-caps-to-isps); [TelecomTV](https://telecomtv.com/content/access-evolution/no-need-for-big-tech-to-cough-up-capex-fees-to-telcos-finds-regulators-group-berec-45652)
- **Commission exploratory consultation (23 Feb–19 May 2023):** 437 contributions, with a summary published 10 Oct 2023. Project DisCo (a pro-CCIA outlet) reports that 67% opposed regulatory intervention in IP interconnection, a figure I did not verify against the Commission's report. TelecomTV said the summary's main takeaways omitted a big-tech capex contribution. — [Benton](https://benton.org/headlines/results-exploratory-consultation-future-electronic-communications-sector-and-its); [Commission summary report PDF (mirror)](https://electronlibre.info/wp-content/uploads/2023/10/Exploratory_Consultation_Summary_Report_for_Publication.pdf); [Project DisCo](https://project-disco.org/european-union/consultation-on-eus-future-connectivity/); [TelecomTV](https://telecomtv.com/content/access-evolution/ec-s-fair-share-ruling-is-mia-48671)
- **Commission White Paper, "How to master Europe's digital infrastructure needs?" (Feb 2024):** it was opened for consultation, and the Internet Society's submission (13 June 2024) opposed network fees. — [ISOC submission, Jun 2024](https://www.internetsociety.org/resources/doc/2024/internet-societys-submission-to-the-consultation-on-the-european-commissions-white-paper-on-how-to-master-europes-digital-infrastructure-needs/)
- **BEREC IP interconnection report, BoR (24) 177 (5 Dec 2024):**
  - The ecosystem "is still steered by functioning market dynamics and cooperative behaviours of market players" and "does not currently necessitate regulatory intervention".
  - The consultation ran 11 June–1 August 2024. Content providers, IXPs and experts mostly supported the report. Several access ISPs disagreed, criticising BEREC for analysing IP interconnection markets "in isolation".
  - [BEREC report page](https://www.berec.europa.eu/en/all-documents/berec/reports/berec-report-on-the-ip-interconnection-ecosystem); [BEREC outcome of PC, BoR (24) 176](https://www.berec.europa.eu/system/files/2024-12/BoR%20%2824%29%20176_BEREC%20Report%20on%20the%20outcome%20on%20PC%20on%20IP-IC%20ecosystem.pdf); [RIPE list summary](https://www.ripe.net/ripe/mail/archives/cooperation-wg/attachments/20240619/cdcb7e19/attachment.html)
- DE-CIX, an IXP operator, said BEREC's draft "essentially corresponds to our own evaluation". — [DE-CIX response](https://www.berec.europa.eu/system/files/2024-12/BoR%20PC09%20%2824%29%2030_DE-CIX.pdf)
- **Digital Networks Act proposal (21 Jan 2026):**
  - Large-traffic content providers are not made financial contributors.
  - It creates a "facility for voluntary conciliation" offered by national regulators, with a BEREC opinion within two months, for disputes between networks and other "ecosystem" actors.
  - It folds the Open Internet Regulation into the DNA.
  - [Jones Day, Feb 2026](https://www.jonesday.com/en/insights/2026/02/european-commission-publishes-proposal-for-a-regulation-for-the-digital-networks-act); [Matheson](https://www.matheson.com/insights/the-digital-networks-act-what-to-expect/)
- **Critics' readings of the proposal:**
  - Euronews flags Article 192(3)(d), on "options proposed by the national regulatory authority for effective cooperation", as vague enough to impose de facto fees. — [Euronews, 3 Feb 2026](https://www.euronews.com/next/2026/02/03/digital-networks-act-backdoors-for-network-fees-and-more)
  - A CCIA-commissioned study (July 2026) says the text already opens two legal routes to fees, including bringing CDNs and private networks into scope under Article 9.2. — [CCIA, Jul 2026](https://ccianet.org/news/2026/07/digital-networks-act-opens-clear-path-to-network-fees-study-warns-as-parliament-risks-making-it-worse)
  - The IMCO committee's draft opinion adds mandatory dispute resolution. — [CCIA, Jul 2026](https://ccianet.org/news/2026/07/digital-networks-act-opens-clear-path-to-network-fees-study-warns-as-parliament-risks-making-it-worse)
  - German broadcaster association VAUNET opposes both fees and the conciliation facility. — [VAUNET, Apr 2026](https://vau.net/wp-content/uploads/2026/04/VAUNET_Position_Paper_DigitalNetworksAct-2026-04-22.pdf)
- **Rapporteur's draft report (MEP Michał Kobosko, ITRE; presented 10 Nov 2026, amendment deadline 12 Nov 2026):**
  - Creates a "significant traffic provider" category (≥2% of peak traffic to EU users) with an obligation to negotiate interconnection.
  - Provides for a binding national-regulator decision if talks fail.
  - Keeps recitals on "disproportionate or unsustainable investment needs" and adds "structural asymmetry in bargaining power".
  - Proposes bringing CDNs into the definition of electronic communications networks.
  - Extends some net-neutrality duties to content providers and CDNs.
  - [Internet Society, Nov 2026](https://www.internetsociety.org/blog/2026/11/digital-networks-act-the-european-parliament-must-correct-course/); [The European Post](https://theeuropeanpost.eu/policy-gazette/digital-networks-act-report-reopens-the-network-fee-fight-in-itre/); [Disruptive Competition Project](https://project-disco.org/european-union/the-digital-networks-acts-wrong-turn/)
- **Italy, AGCOM Resolution 207/25/CONS (adopted 30 Jul 2025):** it brings CDN providers under Italy's general-authorisation regime for electronic communications networks. Netflix (filed 30 Oct 2025), AWS and Cloudflare appealed to the Lazio Regional Administrative Court, arguing it has no legal basis and could set a precedent for network fees. ISOC intervened for Netflix. I found no ruling. — [Bird & Bird, 2025](https://cm.twobirds.com/en/insights/2025/italy/content-delivery-network-and-resolution-no-20725cons-the-applicability-of-the-authorisation-regime-i); [Il Sole 24 Ore](https://en.ilsole24ore.com/art/netflix-and-amazon-challenge-agcom-tar-no-obligations-as-telco-AH3jLUXD); [ISOC, Jul 2026](https://www.internetsociety.org/blog/2026/07/defending-the-open-internet-why-italys-content-delivery-network-decision-matters/)

### Inferences
- EU regulators (BEREC) and the Commission's own proposal have so far **declined to make content senders pay access networks by rule**. Payment stays a matter of voluntary commercial negotiation, with at most a voluntary conciliation forum.
- The live fight is procedural, over whether to add mandatory negotiation and binding arbitration. That would hand access networks leverage to extract payments case by case, as the Korean and German courts did, without an explicit "fee".
- Bringing CDNs into the scope of telecoms regulation (Italy's AGCOM, the Kobosko report) would let regulators treat CDN and cache operators as network operators. That could cut both ways, but it is mainly pushed by access ISPs as a route to fees.
- Every EU proposal frames the **sender (content or CDN) as the possible payer and the access ISP as the recipient**. None proposes that receivers pay content or cache operators.

### Gaps
- The Council's general approach on the DNA, and the final ITRE vote: not found as of 18 Nov 2026.
- The exact text of DNA Articles 191–193 and 9.2: not read in primary form.
- A verified headline percentage from the Commission's 2023 consultation summary: only a secondary source (DisCo, 67%).

## 5. What economic arguments support "receiver pays" vs "sender pays" for cached or CDN content?

### Takeaway
In this debate "sender pays" means the content provider pays the access ISP, the model that ETNO, DT, SK Broadband and Comcast pushed. The case for it rests on concentrated, asymmetric traffic, network investment needs and terminating-access leverage. The case against, made by BEREC, ISOC and content providers, holds that:

- end users already pay for access and request the traffic;
- content providers already fund CDNs and caches that cut ISP costs;
- interconnection markets function;
- Korea's sender-pays rule raised latency and drove out caches.

Arguments for a **receiver paying a cache or CDN owner** appear only indirectly in the record: the receiver avoids transit cost, so cost-sharing of cache fill is justified when the cache is a shared, rival-free benefit.

### Cited Findings
- **For sender pays (content provider pays the access ISP):**
  - Axon Partners, commissioned by ETNO in May 2022, found that six platforms (Alphabet, Apple, Amazon, Meta, Microsoft, Netflix) generated 57% of global traffic in 2021. It said tech firms drove about tenfold traffic growth over ten years with "little or no economic contribution" to networks, and modelled transfers of €10bn, €20bn or €30bn a year to EU operators. — [Advanced Television, May 2022](https://www.advanced-television.com/2022/05/03/europes-telcos-call-for-big-tech-network-cost-contribution/); [Axon Partners](https://axonpartnersgroup.com/europes-internet-ecosystem-socio-economic-benefits-of-a-fairer-balance-between-tech-giants-and-telecom-operators-2/); [Telekom, May 2022](https://www.telekom.com/en/newsroom/latest-updates/news/2022/5/why-internet-companies-should-pay-for-their-data-traffic)
  - DT argues that carrying Meta's traffic "is a valuable service". The German courts accepted that a payment claim exists when the sender continues to use the interconnection after paid terms are offered. — [Telekom, May 2024](https://www.telekom.com/en/newsroom/latest-updates/news/2024/5/cologne-regional-court-rules); [Steptoe](https://www.steptoe.com/en/news-publications/stepahead-antitrust-and-competition-insights/what-is-a-fair-share-of-cost-between-network-operators-and-peering-partners.html)
  - The Seoul court held in 2021 that the content provider receives a "connectivity" service and owes payment, in whatever form. — [Chambers](https://chambers.com/articles/korean-court-ruling-over-a-network-usage-fee-dispute-between-netflix-and-sk-broadband)
  - Comcast (2014) argued that content providers "have always paid for interconnection". — [TechCrunch, Mar 2014](https://techcrunch.com/2014/03/20/netflix-blasts-isps-calls-for-strong-net-neutrality-and-explains-why-it-pays-comcast)
  - The Kobosko report cites "structural asymmetry in bargaining power" and "disproportionate or unsustainable investment needs". — [Internet Society, Nov 2026](https://www.internetsociety.org/blog/2026/11/digital-networks-act-the-european-parliament-must-correct-course/)
  - GSMA (industry-funded, 2026) argues that Korea's rule is misdescribed as sender-pays and finds no harm to network efficiency, openness or innovation. — [GSMA Korea report](https://www.gsma.com/about-us/regions/latin-america-and-the-caribbean/wp-content/uploads/2026/05/GSMA-Reporte-NetNeutrality-KOREA-ENG.pdf)
- **Against sender pays (each side covers its own costs, with ISP access customers paying for access):**
  - BEREC (2022): access costs are covered by ISPs' customers, content providers invest heavily in infrastructure, the two sides are mutually dependent, and there is no evidence of free-riding. — [BEREC BoR (22) 137](https://www.berec.europa.eu/system/files/2022-10/BEREC%20BoR%20%2822%29%20137%20BEREC_preliminary-assessment-payments-CAPs-to-ISPs_0.pdf)
  - Netflix argued double billing (subscribers already pay their ISP), and argued that its free OCAs, cutting at least 95% of traffic, are an in-kind contribution. — [Asiae, Jul 2021](https://www.asiae.co.kr/en/article/2021071610224626530)
  - Hastings (2014) argued that ISPs extract a "toll" because users face high switching costs. — [TechCrunch, Mar 2014](https://techcrunch.com/2014/03/20/netflix-blasts-isps-calls-for-strong-net-neutrality-and-explains-why-it-pays-comcast)
  - On Korean outcomes:
    - Under the 2016 rule, the Facebook cache was disabled and latency for SK users more than quadrupled. — [Internet Society, Sep 2022](https://cfdev.internetsociety.org/blog/2022/09/sender-pays-what-lessons-european-policy-makers-should-take-from-south-korea/)
    - Korean latency rose from about 120 ms (2018) to almost 160 ms two years later. This is an OECD figure cited by an advocacy outlet. — [Project DisCo](https://www.project-disco.org/european-union/091422-south-koreas-internet-traffic-tax/)
    - Analysys Mason (2025) says the regime gave Tier-1 ISPs pricing power, weakened incentives to invest, and coincided with only two new international submarine cables between 2016 and 2024. — [Analysys Mason, 2025](https://www.analysysmason.com/contentassets/5b22d810cda34eec8acdb12170faa1db/analysys_mason_south_korean_interconnection_regulation_implications_2025.pdf)
  - The Internet Society points out that domestic content providers carried much of the cost of Korea's rule because, unlike Facebook, they could not reroute abroad. — [Internet Society, Sep 2022](https://cfdev.internetsociety.org/blog/2022/09/sender-pays-what-lessons-european-policy-makers-should-take-from-south-korea/)
  - BEREC (2024) finds interconnection markets work through cooperative behaviour, and that transit acts as the fallback when direct deals fail. — [BEREC BoR (24) 177 page](https://www.berec.europa.eu/en/all-documents/berec/reports/berec-report-on-the-ip-interconnection-ecosystem); [Mike Blanche response](https://berec.europa.eu/system/files/2024-12/BoR%20PC09%20%2824%29%2002_Mike%20Blanche.pdf)
- **Receiver-side cost logic (why ISPs accept or want caches):**
  - Caches cut the ISP's transit bill. Netflix states this as "minimizing the delivery of traffic that is served over a transit provider", Akamai as "minimize transit and other costs", and Google cites a 70–90% hit rate. — [Netflix Open Connect](https://openconnect.netflix.com/en/); [Akamai AANP FAQ](https://akamai.com/content/dam/site/en/documents/akamai/2021/akamai-accelerated-network-partner-aanp-faq.pdf); [Google GGC](https://support.google.com/interconnect/answer/9058809)
  - At Rwanda's IXP, Akamai left the cache-fill transit cost "to the internal community to decide", and members shared it. — [AfPIF 2015 Report](https://www.afpif.org/wp-content/uploads/2017/09/AfPIF_Report_2015_Maputo_1_0.pdf)

### Inferences
- **The argument for the receiver paying a cache owner** rests on avoided cost. A receiver will pay up to roughly what the cache saves it in transit and performance, minus what it could get free elsewhere, such as a content provider's own free cache or settlement-free peering. Rwanda fits this: members paid toward fill transit because the alternative was each buying international transit for the same content.
- **The case against the receiver paying** rests on two points. The receiver's customers already pay it for access, and in every big dispute large receivers turned the argument around and demanded payment *from* senders. A cache operator charging receivers per Mb is the reverse of the pattern ISPs have fought for, and receivers with alternative paths can route around it, as Facebook in Korea and Meta in Germany did from the sender side.
- **Leverage decides who pays, more than cost.** Payments followed whichever side could credibly degrade or withdraw service while the other could not. Comcast and SK Broadband held captive subscribers. Facebook and Meta had alternative paths. A cache owner's leverage over neighbouring networks is only as strong as the cost and quality gap between the cache and those networks' next-best path to the content.
- **Cost-recovery framing has precedent; usage-toll framing does not.** Precedented framings include sharing fill or transit cost (Rwanda), in-kind contributions (embedded caches) and fixed capacity payments (2014 US deals). A per-Mb charge for content delivered is the framing regulators (BEREC) and courts have avoided endorsing, and content providers reject it as double billing.

### Gaps
- No independent quantitative study was found of what receivers have actually paid for third-party or shared cache access (per Mb or per port), as opposed to what senders paid access ISPs.
- The Axon methodology and its traffic-share threshold: only secondary summaries were read, and the "5% of peak traffic" figure I searched for was not confirmed. The DNA rapporteur uses 2%.
- WIK-Consult's 2022 study on transit and peering competition and other neutral academic economics of two-sided interconnection were not reached within the research budget.
