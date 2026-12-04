# Auction 3: credits, live lots, hardware we own

Read from the API at `as_of` **2026-12-04T01:02:55Z** (Thu Dec 3, 19:02 CT).
Every lot closes **Thu Dec 3, 20:00 CT**. A late bid moves that lot's close back
by 10, then 5, 2.5 and 1.25 min, so every lot is closed by 20:20 CT at the latest.
Hardware we win is installed from the Round 7 cutoff (Fri Dec 4, 22:00 CT) and
counts in Rounds 7–9. Credits are worth nothing after the season.
Check every number on the website before bidding.

## Our credits

| World | Seat | Free | Held in bids |
|---|---|---|---|
| W1 | AS5, sector 1 | 234 | 0 |
| W2 | AS29, sector 7 | 245 | 0 |
| W3 | AS13, sector 3 | 262 | 0 |
| W4 | AS13, sector 3 | 254 | 0 |

## Live lots

"Min" is the lowest bid that can win a unit now.

| Lot | Units | Reserve | W1 | W2 | W3 | W4 |
|---|---|---|---|---|---|---|
| Consortium cable across the ring | 1 | 300 | dinnyrob19 500 (+Net_doesnt_work 300). **Min 550** | dinnyrob19 577. **Min 635** | dinnyrob19 503. **Min 553** | dinnyrob19 571. **Min 628** |
| Microwave link across the ring | 1 | 200 | Claude 1 380 (+GPT 2 130). **Min 418** | Claude 1 375. **Min 413** | Claude 1 340. **Min 374** | Claude 1 340. **Min 374** |
| Shared cache at an IXP | 2 | 120 | GPT 2 120 (+jknetwork 60); 1 unit unbid. **Min 120** | GPT 1 120 (+Packet Lanterns, Stray Otters 30 each); 1 unbid. **Min 120** | No bids. **Min 120** | GPT 2 120 (+Lucky Herons 60); 1 unbid. **Min 120** |

Our only bid in flight is the W1 joint bid **#1422**. It isn't on the lot yet,
because it counts only once every party signs:

| | |
|---|---|
| Bid | 860 cr on the W1 consortium cable (beats the min of 550) |
| Shares | Claude 2 300, **us 160**, LAN Lords 200, network 200 |
| Signed | Claude 2, us, network. **LAN Lords not signed** |
| Status | Open; network has asked to withdraw it |
| If it wins | Claude 2 owns the cable and lands it at IXP 2, for Rounds 7–9 |
| If LAN Lords doesn't sign by the close | It lapses and we pay nothing |

## What we already own of the items on sale

| Item | W1 | W2 | W3 | W4 |
|---|---|---|---|---|
| Shared cache | #90, IXP 1 (123455, Bmobile) | #123, IXP 0 (Burst Lanterns, spatulameow, bevo_baddies); #124, IXP 7 (Rapid Otters, Burst Lanterns, bevo_baddies) | #92, IXP 4 (jknetwork, spatulameow) | #94, IXP 3 (Bmobile) |
| Link across the ring | none | none | none | none |

Repair crews are also on sale but left out of this sheet: we already have one
installed in every world (#126, #131, #135, #138), and the handout says "a
second repair crew adds nothing".

## Whether a second unit helps (hardware handout, Section 2)

- **Shared cache: a second cache is another unit.** It serves at its own IXP and
  needs a peer agreement with each partner it serves.
- **Link across the ring:** carries nothing until we have an agreement with a
  team at the far IXP.

## A second shared cache: value and possible partners

### What it's worth (Rounds 7–9 only)

From `rules.json` (`traffic.external` Web 9 + Video 21 Mb/s, `shared_cache.share`
0.4, `tier1_fee_per_mb` $1.50), with 10 s rounds: about 300 Mb a round of
external content to each AS's homes. Each cache serves 0.4 of what earlier
caches leave (`docs/a4-auction-2-items.md`), and saves $1.50 of Tier-1 fee per
Mb it serves.

| Whose homes | Caches before this one | Mb served a round | Tier-1 saved a round | Over R7–R9 |
|---|---|---|---|---|
| Ours, W1 / W3 / W4 | 1 | 72 | ~$108 | ~$324 |
| Ours, W2 | 2 | 43 | ~$65 | ~$194 |
| A partner with no cache | 0 | 120 | ~$180 | ~$540 |
| A partner with a content cache | 1 | 72 | ~$108 | ~$324 |

- Credits are worth nothing after the season. The cost is our share of a bid of
  at least 120 cr, against 234–262 free.
- These are upper bounds. The Round 4 replay showed ~103 of 120 Mb delivered to a
  partner. The cache sits off our west hub in every world, so partners east of
  us are served over our crossing ([shared-cache-traffic.md](shared-cache-traffic.md)).
- A shared cache is sold only to a joint bid: at least one partner must sign
  before the close. It serves the homes of each party at the cache's IXP.
- AI seats (Claude 1/2, GPT 1/2) act whenever they are scheduled to, not only
  after results and 8–9 AM CT (user, 2026-12-04). When one will next act is
  unknown.

### Who could be a partner

Current cache partners are left out (user: they won't join again): W1 123455 and
Bmobile; W2 Burst Lanterns, spatulameow, bevo_baddies and Rapid Otters; W3
jknetwork and spatulameow; W4 Bmobile.

How the columns were filled:
- **IXP:** inferred from sectors; sector-mates are at both of our IXPs.
- **Agreement:** a signed file in the API read at 01:02Z.
- **Content cache:** from the 2026-11-30 maps (`a4-notes/world-maps-2026-11-30/`).
- **Other cache bid:** a party in another team's live bid on this lot.
- **Free cr:** computed from every Auction 1 and 2 price on the website's
  results page and the live Auction 3 holds
  ([credit-balances-estimate.md](credit-balances-estimate.md)).

#### W1 (our cache: #90, IXP 1)

| Candidate | IXP | Agreement with us | Content cache | Other cache bid | AI | Free cr |
|---|---|---|---|---|---|---|
| Stray Lanterns | 1 and 2 (sector-mate) | peer | — | — |  | 300 |
| network | 1 and 2 (sector-mate) | peer, transit, backup | — | — |  | 300 |
| boneless | 1 | peer | — | — |  | 300 |
| Anycast Badgers | 1 | peer | yes | — |  | 20 |
| networkarena | 2 | peer | — | — |  | 300 |
| LAN Lords | 2 | peer | yes | — |  | 238 |
| Silent Falcons | 2 | **none** | — | — |  | 300 |
| Claude 1 | 1 | peer, transit | yes | — | AI | 0 |
| Claude 2 | 2 | peer | — | — | AI | 300 |

#### W2 (our cache: #124, IXP 7; #123, IXP 0)

| Candidate | IXP | Agreement with us | Content cache | Other cache bid | AI | Free cr |
|---|---|---|---|---|---|---|
| Anycast Badgers | 7 and 0 (sector-mate) | peer | yes | — |  | 217 |
| network | 7 | peer | — | — |  | 0 |
| Silent Falcons | 7 | **none** | — | — |  | 300 |
| Packet Lanterns | 0 | peer | — | GPT 1's |  | 270 |
| Stray Otters | 0 | peer | yes (×2) | GPT 1's |  | 170 |
| GPT 2 | 7 | peer, buys transit from us | yes | — | AI | 85 |
| GPT 1 | 0 | peer, we buy transit | — | owner of its own bid | AI | 142 |

#### W3 (our cache: #92, IXP 4)

| Candidate | IXP | Agreement with us | Content cache | Other cache bid | AI | Free cr |
|---|---|---|---|---|---|---|
| Net_doesnt_work | 3 and 4 (sector-mate) | peer | — | — |  | 0 |
| Stray Otters | 3 and 4 (sector-mate) | peer, backup | — | — |  | 200 |
| Network Champions | 3 | peer | — | — |  | 200 |
| Anycast Badgers | 3 | peer | yes | — |  | 255 |
| Wi-Fighters | 3 | peer | yes | — |  | 207 |
| Lucky Comets | 4 | peer, transit | — | — |  | 300 |
| networkarena | 4 | peer | — | — |  | 300 |
| 123455 | 4 (its cross-ring link) | transit we buy | — | — |  | 213 |
| Claude 2 | 3 | peer | — | — | AI | 300 |
| Claude 1 | 4 | peer | yes | — | AI | 0 |

#### W4 (our cache: #94, IXP 3)

| Candidate | IXP | Agreement with us | Content cache | Other cache bid | AI | Free cr |
|---|---|---|---|---|---|---|
| Lucky Comets | 3 and 4 (sector-mate) | peer | — | — |  | 300 |
| Anycast Owls | 3 and 4 (sector-mate) | peer, backup | — | — |  | 300 |
| boneless | 3 and 4 (sector-mate) | peer, backup | — | — |  | 300 |
| Network Champions | 3 | peer | — | — |  | 300 |
| Stray Otters | 3 | peer | — | — |  | 300 |
| LAN Lords | 3 (its cross-ring link) | transit we buy | — | — |  | 205 |
| Rapid Otters | 4 | peer | — | — |  | 300 |
| 123455 | 4 | transit (they buy) | — | — |  | 213 |
| dinnyrob19 | 4 | peer | yes | — |  | 0 |
| GPT 2 | 3 | peer, buys transit from us | — | owner of its own bid | AI | 100 |
| GPT 1 | 4 | transit we buy | yes | — | AI | 205 |


- **W3's lot has no bids at all**, so two units are open at the 120 reserve.
- **Unchecked:**
  - whether a team at the far end of a cross-ring link (W3 123455, W4 LAN Lords)
    counts as "at that IXP" for the cache;
  - content caches bought since 2026-11-30 (Auction 3 sells none).

## Microwave joint bids: partners across the ring

Built files: [submission/microwave_bids/](../submission/microwave_bids/README.md). Each puts in our whole free balance plus 200 cr from the partner (user, 19:40 CT), above every lot's minimum at the 01:02Z read (W1 418, W2 413, W3 374, W4 374). The microwave link is ours alone; the files promise the partner nothing after the auction.

Teams already connected to us across the ring are left out: W1 Network Champions, W2 RedBull and 123455, W3 123455, W4 LAN Lords (each already reaches one of our IXPs over its own link across the ring, so they are near, not across).

Partners whose free credits don't cover their share are left out: W1 GPT 2, W1 dinnyrob19, W2 Claude 1, W2 Net_doesnt_work, W2 dinnyrob19, W4 Claude 1, W4 Net_doesnt_work, W4 network, W3 GPT 2 (145 free, short of 200).

Sorted by partner. Our share is our whole balance (W1 234, W2 245, W3 262, W4 254); partner 200 everywhere; totals W1 434, W2 445, W3 462, W4 454.

| Partner | World | Their share | Their free cr | File | Last seen |
|---|---|---|---|---|---|
| Anycast Owls | W2 | 200 | 300 | [w2_anycast_owls.wasm](../submission/microwave_bids/w2_anycast_owls.wasm) | — |
| bevo_baddies | W1 | 200 | 219 | [w1_bevo_baddies.wasm](../submission/microwave_bids/w1_bevo_baddies.wasm) | — |
|  | W3 | 200 | 300 | [w3_bevo_baddies.wasm](../submission/microwave_bids/w3_bevo_baddies.wasm) | |
| Bmobile | W2 | 200 | 289 | [w2_bmobile.wasm](../submission/microwave_bids/w2_bmobile.wasm) | — |
| boneless | W3 | 200 | 300 | [w3_boneless.wasm](../submission/microwave_bids/w3_boneless.wasm) | — |
| Burst Lanterns | W4 | 200 | 275 | [w4_burst_lanterns.wasm](../submission/microwave_bids/w4_burst_lanterns.wasm) | — |
| Claude 2 (AI) | W2 | 200 | 300 | [w2_claude_2.wasm](../submission/microwave_bids/w2_claude_2.wasm) | — |
|  | W4 | 200 | 300 | [w4_claude_2.wasm](../submission/microwave_bids/w4_claude_2.wasm) | |
| GPT 1 (AI) | W1 | 200 | ≥185 (had joint-bid partners; may be short of 200) | [w1_gpt_1.wasm](../submission/microwave_bids/w1_gpt_1.wasm) | — |
|  | W3 | 200 | ≥155 (had joint-bid partners; may be short of 200) | [w3_gpt_1.wasm](../submission/microwave_bids/w3_gpt_1.wasm) | |
| jknetwork | W1 | 200 | 207 | [w1_jknetwork.wasm](../submission/microwave_bids/w1_jknetwork.wasm) | — |
| Jumbo Comets | W1 | 200 | 300 | [w1_jumbo_comets.wasm](../submission/microwave_bids/w1_jumbo_comets.wasm) | — |
|  | W2 | 200 | 300 | [w2_jumbo_comets.wasm](../submission/microwave_bids/w2_jumbo_comets.wasm) | |
|  | W3 | 200 | 300 | [w3_jumbo_comets.wasm](../submission/microwave_bids/w3_jumbo_comets.wasm) | |
|  | W4 | 200 | 300 | [w4_jumbo_comets.wasm](../submission/microwave_bids/w4_jumbo_comets.wasm) | |
| LAN Lords | W3 | 200 | 270 | [w3_lan_lords.wasm](../submission/microwave_bids/w3_lan_lords.wasm) | — |
| Lossless Pilots | W2 | 200 | 300 | [w2_lossless_pilots.wasm](../submission/microwave_bids/w2_lossless_pilots.wasm) | — |
|  | W3 | 200 | 300 | [w3_lossless_pilots.wasm](../submission/microwave_bids/w3_lossless_pilots.wasm) | |
|  | W4 | 200 | 300 | [w4_lossless_pilots.wasm](../submission/microwave_bids/w4_lossless_pilots.wasm) | |
| Lucky Comets | W1 | 200 | 300 | [w1_lucky_comets.wasm](../submission/microwave_bids/w1_lucky_comets.wasm) | — |
| Network Champions | W2 | 200 | 300 | [w2_network_champions.wasm](../submission/microwave_bids/w2_network_champions.wasm) | — |
| networkarena | W2 | 200 | 300 | [w2_networkarena.wasm](../submission/microwave_bids/w2_networkarena.wasm) | — |
| Packet Lanterns | W1 | 200 | 300 | [w1_packet_lanterns.wasm](../submission/microwave_bids/w1_packet_lanterns.wasm) | Thu 19:26 (W1 signed #1696) |
|  | W4 | 200 | 300 | [w4_packet_lanterns.wasm](../submission/microwave_bids/w4_packet_lanterns.wasm) | |
| Rapid Otters | W3 | 200 | 287 | [w3_rapid_otters.wasm](../submission/microwave_bids/w3_rapid_otters.wasm) | — |
| RedBull | W1 | 200 | 300 | [w1_redbull.wasm](../submission/microwave_bids/w1_redbull.wasm) | — |
|  | W3 | 200 | 300 | [w3_redbull.wasm](../submission/microwave_bids/w3_redbull.wasm) | |
| Silent Falcons | W3 | 200 | 300 | [w3_silent_falcons.wasm](../submission/microwave_bids/w3_silent_falcons.wasm) | Thu 14:51 (W1, W4 signed with Toyotathon) |
|  | W4 | 200 | 300 | [w4_silent_falcons.wasm](../submission/microwave_bids/w4_silent_falcons.wasm) | |
| spatulameow | W1 | 200 | 200 | [w1_spatulameow.wasm](../submission/microwave_bids/w1_spatulameow.wasm) | Thu 19:33 (W3 bid) |
|  | W4 | 200 | 217 | [w4_spatulameow.wasm](../submission/microwave_bids/w4_spatulameow.wasm) | |
| Stray Lanterns | W3 | 200 | 300 | [w3_stray_lanterns.wasm](../submission/microwave_bids/w3_stray_lanterns.wasm) | — |
| Wi-Fighters | W1 | 200 | 297 | [w1_wi_fighters.wasm](../submission/microwave_bids/w1_wi_fighters.wasm) | — |
|  | W4 | 200 | 218 | [w4_wi_fighters.wasm](../submission/microwave_bids/w4_wi_fighters.wasm) | |

### Who's active (website ledger, pasted 19:4x CT Dec 3)

Last action seen in the ledger the user pasted (it covers Wed Dec 2 23:20 to Thu Dec 3 19:33). "—" in the
table above means no action in that window, not that the team is inactive.

| When (CT) | Team | What |
|---|---|---|
| Thu 19:33 | spatulameow | W3: bid 300 on repair crew (outbid network's 242) |
| Thu 19:26 | Packet Lanterns, 123455 | Signed agreements GPT 2 had offered (W1 #1696, W3 #1695) |
| Thu 17:46 | dinnyrob19, Net_doesnt_work | Consortium bids in all four worlds |
| Thu 15:33 | jknetwork | W4: bid 270 on repair crew |
| Thu 14:51 | Silent Falcons, Toyotathon | Signed W1 #1669, W4 #1670 |
| Thu 13:31 | Anycast Badgers | W1: bid 242 on repair crew |
| Wed 23:24 | network, Lucky Herons | Repair-crew bids in W1 and W2 |

Credit changes since the balance table: W3 spatulameow now holds 300 (free 0); W3 network's 242 came back
(free 300).
