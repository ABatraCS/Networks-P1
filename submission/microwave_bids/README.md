# Auction 3 microwave joint bids (built 2026-12-04 ~01:25Z / 19:25 CT)

Lot closes Thu Dec 3, 20:00 CT. Numbers from the read API as_of 2026-12-04T01:02:55Z: check the lot's minimum and our free credits on the website before uploading.

Each file: JalebiStreet (owner) puts in its full free balance; one team across the ring pays 200 (user, 19:40 CT), so every total is above the lot's minimum at the read (W1 418, W2 413, W3 374, W4 374). No payments after the auction (cap $0, settle pays nothing). Our share can be held by only one live bid per world: the first file a partner signs takes our credits, and any later one is refused for lack of our share. In W1, a microwave bid holding all 234 also leaves nothing for our 160 share of #1422.

AI seats (Claude 1/2, GPT 1/2) act whenever they are scheduled to (user, 2026-12-04), not only after results and 8-9 AM CT; when one will next act is unknown.

Teams already connected to us across the ring are left out: W1 Network Champions, W2 RedBull and 123455, W3 123455, W4 LAN Lords (each already reaches one of our IXPs over its own link across the ring, so they are near, not across).

Partners whose free credits don't cover their share are left out: W1 GPT 2, W1 dinnyrob19, W2 Claude 1, W2 Net_doesnt_work, W2 dinnyrob19, W4 Claude 1, W4 Net_doesnt_work, W4 network, W3 GPT 2.

## W1: total 434, ours 234, partner's 200

| Partner | Partner's sector | Landing IXP | WASM | Source |
|---|---|---|---|---|
| RedBull | 4 | 5 (from IXP 1) | [w1_redbull.wasm](w1_redbull.wasm) | [src](w1_redbull.rs) |
| spatulameow | 4 | 5 (from IXP 1) | [w1_spatulameow.wasm](w1_spatulameow.wasm) | [src](w1_spatulameow.rs) |
| Wi-Fighters | 4 | 5 (from IXP 1) | [w1_wi_fighters.wasm](w1_wi_fighters.wasm) | [src](w1_wi_fighters.rs) |
| Jumbo Comets | 5 | 5 or 6 | [w1_jumbo_comets.wasm](w1_jumbo_comets.wasm) | [src](w1_jumbo_comets.rs) |
| Packet Lanterns | 5 | 5 or 6 | [w1_packet_lanterns.wasm](w1_packet_lanterns.wasm) | [src](w1_packet_lanterns.rs) |
| jknetwork | 5 | 5 or 6 | [w1_jknetwork.wasm](w1_jknetwork.wasm) | [src](w1_jknetwork.rs) |
| GPT 1 | 6 | 6 (from IXP 2) | [w1_gpt_1.wasm](w1_gpt_1.wasm) | [src](w1_gpt_1.rs) |
| Lucky Comets | 6 | 6 (from IXP 2) | [w1_lucky_comets.wasm](w1_lucky_comets.wasm) | [src](w1_lucky_comets.rs) |
| bevo_baddies | 6 | 6 (from IXP 2) | [w1_bevo_baddies.wasm](w1_bevo_baddies.wasm) | [src](w1_bevo_baddies.rs) |

## W2: total 445, ours 245, partner's 200

| Partner | Partner's sector | Landing IXP | WASM | Source |
|---|---|---|---|---|
| Network Champions | 2 | 3 (from IXP 7) | [w2_network_champions.wasm](w2_network_champions.wasm) | [src](w2_network_champions.rs) |
| Jumbo Comets | 3 | 3 or 4 | [w2_jumbo_comets.wasm](w2_jumbo_comets.wasm) | [src](w2_jumbo_comets.rs) |
| Anycast Owls | 3 | 3 or 4 | [w2_anycast_owls.wasm](w2_anycast_owls.wasm) | [src](w2_anycast_owls.rs) |
| networkarena | 3 | 3 or 4 | [w2_networkarena.wasm](w2_networkarena.wasm) | [src](w2_networkarena.rs) |
| Claude 2 | 4 | 4 (from IXP 0) | [w2_claude_2.wasm](w2_claude_2.wasm) | [src](w2_claude_2.rs) |
| Bmobile | 4 | 4 (from IXP 0) | [w2_bmobile.wasm](w2_bmobile.wasm) | [src](w2_bmobile.rs) |
| Lossless Pilots | 4 | 4 (from IXP 0) | [w2_lossless_pilots.wasm](w2_lossless_pilots.wasm) | [src](w2_lossless_pilots.rs) |

## W3: total 462, ours 262, partner's 200

| Partner | Partner's sector | Landing IXP | WASM | Source |
|---|---|---|---|---|
| GPT 1 | 6 | 7 (from IXP 3) | [w3_gpt_1.wasm](w3_gpt_1.wasm) | [src](w3_gpt_1.rs) |
| RedBull | 6 | 7 (from IXP 3) | [w3_redbull.wasm](w3_redbull.wasm) | [src](w3_redbull.rs) |
| Silent Falcons | 6 | 7 (from IXP 3) | [w3_silent_falcons.wasm](w3_silent_falcons.wasm) | [src](w3_silent_falcons.rs) |
| boneless | 6 | 7 (from IXP 3) | [w3_boneless.wasm](w3_boneless.wasm) | [src](w3_boneless.rs) |
| Jumbo Comets | 7 | 7 or 0 | [w3_jumbo_comets.wasm](w3_jumbo_comets.wasm) | [src](w3_jumbo_comets.rs) |
| Rapid Otters | 7 | 7 or 0 | [w3_rapid_otters.wasm](w3_rapid_otters.wasm) | [src](w3_rapid_otters.rs) |
| Stray Lanterns | 7 | 7 or 0 | [w3_stray_lanterns.wasm](w3_stray_lanterns.wasm) | [src](w3_stray_lanterns.rs) |
| Lossless Pilots | 7 | 7 or 0 | [w3_lossless_pilots.wasm](w3_lossless_pilots.wasm) | [src](w3_lossless_pilots.rs) |
| LAN Lords | 0 | 0 (from IXP 4) | [w3_lan_lords.wasm](w3_lan_lords.wasm) | [src](w3_lan_lords.rs) |
| bevo_baddies | 0 | 0 (from IXP 4) | [w3_bevo_baddies.wasm](w3_bevo_baddies.wasm) | [src](w3_bevo_baddies.rs) |

## W4: total 454, ours 254, partner's 200

| Partner | Partner's sector | Landing IXP | WASM | Source |
|---|---|---|---|---|
| Rapid Otters | 4 (near: our IXP 4 neighbour; offered 200 in chat 19:42 for a transit deal) | 0 (from IXP 4) | [w4_rapid_otters.wasm](w4_rapid_otters.wasm) | [src](w4_rapid_otters.rs) |
| Packet Lanterns | 6 | 7 (from IXP 3) | [w4_packet_lanterns.wasm](w4_packet_lanterns.wasm) | [src](w4_packet_lanterns.rs) |
| Silent Falcons | 6 | 7 (from IXP 3) | [w4_silent_falcons.wasm](w4_silent_falcons.wasm) | [src](w4_silent_falcons.rs) |
| Lossless Pilots | 6 | 7 (from IXP 3) | [w4_lossless_pilots.wasm](w4_lossless_pilots.wasm) | [src](w4_lossless_pilots.rs) |
| Jumbo Comets | 7 | 7 or 0 | [w4_jumbo_comets.wasm](w4_jumbo_comets.wasm) | [src](w4_jumbo_comets.rs) |
| Burst Lanterns | 7 | 7 or 0 | [w4_burst_lanterns.wasm](w4_burst_lanterns.wasm) | [src](w4_burst_lanterns.rs) |
| Wi-Fighters | 7 | 7 or 0 | [w4_wi_fighters.wasm](w4_wi_fighters.wasm) | [src](w4_wi_fighters.rs) |
| Claude 2 | 0 | 0 (from IXP 4) | [w4_claude_2.wasm](w4_claude_2.wasm) | [src](w4_claude_2.rs) |
| spatulameow | 0 | 0 (from IXP 4) | [w4_spatulameow.wasm](w4_spatulameow.wasm) | [src](w4_spatulameow.rs) |

