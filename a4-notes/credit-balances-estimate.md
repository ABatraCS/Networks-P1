# Credits left per team, all worlds (before Auction 3 closes)

Computed 2026-12-03 ~19:45 CT. Replaces the earlier estimate: prices now come from the website's
"Results and sales" pages for Auctions 1 and 2 (screenshots the user pasted; transcribed in
[auction-results-a1-a2.py](auction-results-a1-a2.py)). Auction 3 holds are from the read API
as_of 2026-12-04T01:02:55Z (unchanged at 01:27:45Z), plus the ledger the user pasted: at 19:33 CT spatulameow bid 300 on the W3 repair crew and network's 242 there came back (W3 rows below updated). Check the website before acting.

## Method

- Income: 100 at open (Nov 9), +100 each Monday (Nov 16, 23, 30). Before each Monday's grant the balance is cut
  to 200 (`credits.carry_max`), so nobody holds more than 300.
- Spend: Auction 1 (closed Nov 11) and Auction 2 (closed Nov 18) winning prices, each winner paying its own bid.
  For our five shared-cache joint bids each party's share is counted (#990, #991, #996, #998, #999).
  One trade: W4 dinnyrob19 sold low-latency access to Lucky Herons for 20 cr (Nov 30, after the grant).
- Free now = that balance minus what the team holds in live Auction 3 bids (lead: amount minus partners' shares).
- **Check:** matches our own balances in all four worlds, and every team that holds its whole balance in Auction 3
  holds exactly the computed total (dinnyrob19 200 / 277 / 203 / 271, Claude 1 250 / 245 / 210 / 210, Lucky Herons
  and Net_doesnt_work 300).
- **Not exact:** where a team paid more than it could have alone, the lot was a joint bid whose partners aren't
  shown (W1 GPT 1 shared cache, W3 GPT 1 shared cache, W4 jknetwork shared cache, W4 bevo_baddies microwave). The
  lead's free credits are then at least the figure shown, and some unknown partner has less than shown.
- **W1 #1422 is not counted** (open; LAN Lords unsigned). If it lands: Claude 2 300, us 160, LAN Lords 200, network 200.

## W1

| Team | A1 spent | A2 spent | Total now | Held in A3 | Free | Held in |
|---|---:|---:|---:|---:|---:|---|
| boneless | 0 | 0 | 300 | 0 | 300 | — |
| Bmobile | 75 | 25 | 300 | 0 | 300 | — |
| Stray Lanterns | 0 | 0 | 300 | 0 | 300 | — |
| network | 0 | 0 | 300 | 0 | 300 | — |
| Claude 2 | 0 | 0 | 300 | 0 | 300 | — |
| Silent Falcons | 0 | 0 | 300 | 0 | 300 | — |
| networkarena | 76 | 0 | 300 | 0 | 300 | — |
| Anycast Owls | 0 | 0 | 300 | 0 | 300 | — |
| RedBull | 0 | 0 | 300 | 0 | 300 | — |
| Jumbo Comets | 0 | 0 | 300 | 0 | 300 | — |
| Packet Lanterns | 0 | 0 | 300 | 0 | 300 | — |
| Lucky Comets | 0 | 0 | 300 | 0 | 300 | — |
| Lossless Pilots | 0 | 0 | 300 | 0 | 300 | — |
| Toyotathon | 30 | 72 | 298 | 0 | 298 | — |
| Wi-Fighters | 0 | 103 | 297 | 0 | 297 | — |
| Burst Lanterns | 0 | 137 | 263 | 0 | 263 | — |
| LAN Lords | 24 | 138 | 238 | 0 | 238 | — |
| JalebiStreet | 41 | 125 | 234 | 0 | 234 | — |
| bevo_baddies | 76 | 105 | 219 | 0 | 219 | — |
| Rapid Otters | 92 | 97 | 211 | 0 | 211 | — |
| jknetwork | 0 | 133 | 267 | 60 | 207 | shared_cache 60 (share) |
| Stray Otters | 0 | 194 | 206 | 0 | 206 | — |
| 123455 | 98 | 102 | 200 | 0 | 200 | — |
| spatulameow | 0 | 200 | 200 | 0 | 200 | — |
| Network Champions | 13 | 187 | 200 | 0 | 200 | — |
| GPT 1 | 0 | 215 | 185 | 0 | ≥185* | — |
| GPT 2 | 0 | 130 | 270 | 190 | 80 | microwave 130 (share), shared_cache 60 |
| Anycast Badgers | 42 | 96 | 262 | 242 | 20 | repair_crew 242 |
| Claude 1 | 0 | 150 | 250 | 250 | 0 | microwave 250 |
| dinnyrob19 | 91 | 109 | 200 | 200 | 0 | consortium 200 |
| Lucky Herons | 0 | 0 | 300 | 300 | 0 | repair_crew 300 |
| Net_doesnt_work | 0 | 0 | 300 | 300 | 0 | consortium 300 (share) |

## W2

| Team | A1 spent | A2 spent | Total now | Held in A3 | Free | Held in |
|---|---:|---:|---:|---:|---:|---|
| spatulameow | 0 | 25 | 300 | 0 | 300 | — |
| Stray Lanterns | 13 | 0 | 300 | 0 | 300 | — |
| boneless | 9 | 0 | 300 | 0 | 300 | — |
| Network Champions | 6 | 0 | 300 | 0 | 300 | — |
| Jumbo Comets | 0 | 0 | 300 | 0 | 300 | — |
| RedBull | 96 | 0 | 300 | 0 | 300 | — |
| Anycast Owls | 0 | 0 | 300 | 0 | 300 | — |
| networkarena | 97 | 0 | 300 | 0 | 300 | — |
| Claude 2 | 0 | 0 | 300 | 0 | 300 | — |
| Lossless Pilots | 0 | 0 | 300 | 0 | 300 | — |
| Lucky Comets | 0 | 0 | 300 | 0 | 300 | — |
| Silent Falcons | 0 | 0 | 300 | 0 | 300 | — |
| Toyotathon | 20 | 88 | 292 | 0 | 292 | — |
| jknetwork | 0 | 110 | 290 | 0 | 290 | — |
| Bmobile | 89 | 22 | 289 | 0 | 289 | — |
| Packet Lanterns | 0 | 0 | 300 | 30 | 270 | shared_cache 30 (share) |
| Rapid Otters | 92 | 47 | 261 | 0 | 261 | — |
| bevo_baddies | 94 | 50 | 256 | 0 | 256 | — |
| Burst Lanterns | 0 | 154 | 246 | 0 | 246 | — |
| JalebiStreet | 16 | 139 | 245 | 0 | 245 | — |
| Anycast Badgers | 7 | 176 | 217 | 0 | 217 | — |
| Wi-Fighters | 0 | 186 | 214 | 0 | 214 | — |
| LAN Lords | 15 | 183 | 202 | 0 | 202 | — |
| 123455 | 99 | 101 | 200 | 0 | 200 | — |
| Stray Otters | 0 | 200 | 200 | 30 | 170 | shared_cache 30 (share) |
| GPT 1 | 0 | 198 | 202 | 60 | 142 | shared_cache 60 |
| GPT 2 | 0 | 185 | 215 | 130 | 85 | microwave 130 (share) |
| Claude 1 | 0 | 155 | 245 | 245 | 0 | microwave 245 |
| Net_doesnt_work | 0 | 0 | 300 | 300 | 0 | consortium 300 (share) |
| dinnyrob19 | 13 | 110 | 277 | 277 | 0 | consortium 277 |
| Lucky Herons | 0 | 0 | 300 | 300 | 0 | repair_crew 300 |
| network | 0 | 0 | 300 | 300 | 0 | repair_crew 300 |

## W3

| Team | A1 spent | A2 spent | Total now | Held in A3 | Free | Held in |
|---|---:|---:|---:|---:|---:|---|
| bevo_baddies | 92 | 0 | 300 | 0 | 300 | — |
| Claude 2 | 0 | 0 | 300 | 0 | 300 | — |
| Lucky Comets | 92 | 0 | 300 | 0 | 300 | — |
| spatulameow | 0 | 25 | 300 | 300 | 0 | repair_crew 300 |
| networkarena | 92 | 0 | 300 | 0 | 300 | — |
| Packet Lanterns | 0 | 0 | 300 | 0 | 300 | — |
| Anycast Owls | 0 | 0 | 300 | 0 | 300 | — |
| RedBull | 0 | 0 | 300 | 0 | 300 | — |
| Silent Falcons | 0 | 0 | 300 | 0 | 300 | — |
| boneless | 3 | 0 | 300 | 0 | 300 | — |
| Jumbo Comets | 0 | 0 | 300 | 0 | 300 | — |
| Stray Lanterns | 12 | 0 | 300 | 0 | 300 | — |
| Lossless Pilots | 0 | 0 | 300 | 0 | 300 | — |
| Bmobile | 94 | 16 | 290 | 0 | 290 | — |
| Rapid Otters | 96 | 17 | 287 | 0 | 287 | — |
| Toyotathon | 99 | 17 | 284 | 0 | 284 | — |
| LAN Lords | 25 | 105 | 270 | 0 | 270 | — |
| Burst Lanterns | 7 | 129 | 264 | 0 | 264 | — |
| JalebiStreet | 16 | 122 | 262 | 0 | 262 | — |
| Anycast Badgers | 14 | 131 | 255 | 0 | 255 | — |
| jknetwork | 0 | 150 | 250 | 0 | 250 | — |
| 123455 | 4 | 183 | 213 | 0 | 213 | — |
| Wi-Fighters | 0 | 193 | 207 | 0 | 207 | — |
| Network Champions | 0 | 200 | 200 | 0 | 200 | — |
| Stray Otters | 0 | 200 | 200 | 0 | 200 | — |
| GPT 1 | 0 | 245 | 155 | 0 | ≥155* | — |
| GPT 2 | 0 | 125 | 275 | 130 | 145 | microwave 130 (share) |
| network | 0 | 0 | 300 | 0 | 300 | — |
| dinnyrob19 | 12 | 185 | 203 | 203 | 0 | consortium 203 |
| Net_doesnt_work | 0 | 0 | 300 | 300 | 0 | consortium 300 (share) |
| Claude 1 | 0 | 190 | 210 | 210 | 0 | microwave 210 |
| Lucky Herons | 0 | 0 | 300 | 300 | 0 | repair_crew 300 |

## W4

| Team | A1 spent | A2 spent | Total now | Held in A3 | Free | Held in |
|---|---:|---:|---:|---:|---:|---|
| Claude 2 | 0 | 14 | 300 | 0 | 300 | — |
| RedBull | 93 | 0 | 300 | 0 | 300 | — |
| Stray Lanterns | 12 | 0 | 300 | 0 | 300 | — |
| Network Champions | 6 | 0 | 300 | 0 | 300 | — |
| Stray Otters | 0 | 0 | 300 | 0 | 300 | — |
| Lucky Comets | 0 | 0 | 300 | 0 | 300 | — |
| Anycast Owls | 0 | 0 | 300 | 0 | 300 | — |
| boneless | 0 | 0 | 300 | 0 | 300 | — |
| Rapid Otters | 92 | 0 | 300 | 0 | 300 | — |
| Toyotathon | 97 | 0 | 300 | 0 | 300 | — |
| networkarena | 92 | 0 | 300 | 0 | 300 | — |
| Packet Lanterns | 0 | 0 | 300 | 0 | 300 | — |
| Silent Falcons | 0 | 0 | 300 | 0 | 300 | — |
| Lossless Pilots | 0 | 0 | 300 | 0 | 300 | — |
| Jumbo Comets | 0 | 0 | 300 | 0 | 300 | — |
| Burst Lanterns | 0 | 125 | 275 | 0 | 275 | — |
| Anycast Badgers | 24 | 119 | 257 | 0 | 257 | — |
| JalebiStreet | 15 | 131 | 254 | 0 | 254 | — |
| Bmobile | 94 | 61 | 245 | 0 | 245 | — |
| Lucky Herons | 0 | 0 | 280 | 60 | 220 | shared_cache 60 (share) |
| Wi-Fighters | 0 | 182 | 218 | 0 | 218 | — |
| spatulameow | 0 | 183 | 217 | 0 | 217 | — |
| 123455 | 4 | 183 | 213 | 0 | 213 | — |
| GPT 1 | 0 | 195 | 205 | 0 | 205 | — |
| LAN Lords | 12 | 183 | 205 | 0 | 205 | — |
| bevo_baddies | 92 | 201 | 107 | 0 | ≥107* | — |
| GPT 2 | 0 | 110 | 290 | 190 | 100 | microwave 130 (share), shared_cache 60 |
| network | 0 | 0 | 300 | 242 | 58 | repair_crew 242 |
| Net_doesnt_work | 0 | 0 | 300 | 300 | 0 | consortium 300 (share) |
| dinnyrob19 | 12 | 137 | 271 | 271 | 0 | consortium 271 |
| Claude 1 | 0 | 190 | 210 | 210 | 0 | microwave 210 |
| jknetwork | 3 | 166 | 231 | 270 | ≥0* | repair_crew 270 |

\* joint-bid partners paid part of an Auction 1/2 lot; see Method.
