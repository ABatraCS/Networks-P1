# Round 1 review (Tue Nov 10, 20:00 cutoff)

> Historical material, archived 2026-11-16. Claims, proposals and measurements
> below describe the original date; they are not current instructions. See
> [the archive index](../README.md).

Written 2026-11-11 from the website downloads in [runs/a4-r1/](../../runs/a4-r1/) (statements and switch logs, all four worlds),
decoded with `a4_diary` (build 11101941, diary format 5, the V8 upload). Delivery and drop counts in the logs are **sampled
traces**, not full traffic: use them for rates and locations, not totals. The replay and the website's failure list were not
downloaded, so failure causes (pass vs single link) are inferred from our own switches.

## Scores

| World | Our AS (sector) | Utility | Floor | Par | Score | Homes | Companies | Tier-1 fee (Mb) | Settlements |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| W1 | 5 (1) | $1,503 | −$86 | $2,789 | **55.3** | $2,571 | $781 | $1,849 (1,233) | none |
| W2 | 29 (7) | $1,475 | −$30 | $2,727 | **54.6** | $2,432 | $889 | $1,845 (1,230) | none |
| W3 | 13 (3) | $1,596 | $11 | $3,031 | **52.5** | $2,317 | $1,142 | $1,862 (1,241) | none |
| W4 | 13 (3) | $2,275 | $58 | $3,119 | **72.4** | $2,657 | $1,061 | $1,522 (1,014) | AS 19 paid us $79 (transit) |

Par − floor is about $2,900, so **$100 of utility ≈ 3.4 score points** per world-round. (The estimate of 4.5 in
[hardware-strategy.md](hardware-strategy.md) used local runs; this is the real scale.) No program, policy or settlement failed;
routes settled in every world.

## Agreements in force (from our switch's port list)

| World | Neighbours connected | Missing sector-mates | Missing adjacent-sector ASes |
|---|---:|---|---|
| W1 | 6 of 11 | none | 1, 2 (west); 9, 11, 12 (east) |
| W2 | 7 of 11 | none | 25, 27 (west); 1, 2 (east) |
| W3 | 7 of 11 | **14** | 9 (west); 17, 20 (east) |
| W4 | 9 of 11 + AS 19 as transit customer | none | 9 (west); 17 (east) |

W4, the best-peered world, has the lowest Tier-1 bill and the highest score. Local sims value each missing adjacent peering at
~$125/round and a missing sector-mate at ~$600: roughly **+$625 (W1), +$500 (W2), +$975 (W3), +$250 (W4)** a round if all were
signed, about +21, +17, +33 and +8 points. **Getting the missing peerings signed is the biggest lever we have**, bigger than any hardware.

## Failures our switches saw

| World | Event | Detected down | Back up | Lasted |
|---|---|---:|---:|---:|
| W1 | Link to AS 4 at IXP 1 (border probe silence) | 2.70 s | 4.01 s | 1.3 s |
| W1 | **Our crossing** (hello timeout) | 3.40 s | 5.01 s | 1.6 s |
| W2 | **Our crossing** | 7.80 s | 9.41 s | 1.6 s |
| W3 | Link to sector-mate AS 16 at IXP 3 | 2.70 s | 4.01 s | 1.3 s |
| W4 | none | | | |

- Our crossing failed in 2 of 4 worlds in one round; a neighbour's link in 2 more. Failures are **frequent but short** (1.3-1.6 s),
  much shorter than the 4 s outages in our local tests. Detection worked: borders in ~0.7 s via probes, the crossing via hellos,
  and every switch learned of it within 16 ms.
- Repair crew re-estimate: a 4 s crossing outage cost $647 locally, so ~1.6 s costs ~$260 and a crew (half as long) saves ~$130
  per event, ~$200 as a transit provider. At ~0.5-1 events per world-round (this round's rate), that is **~$65-200 a round**,
  **$500-1,600 over Rounds 2-9**. One round is a small sample; R29 says every sector and pass is hit equally often over the season.

## Where traffic was lost

- **The Tier-1 is the main drop point.** Almost all queue-full drops in our samples are inside the Tier-1 (switch 1000), on traffic
  we already paid $1.50/Mb to send. Our Web/Video leaving via the Tier-1 arrived on time 82-92%; via peers 94-98%.
  Inbound Web/Video was 100% on time by both routes.
- **Our own hubs drop little** (5-17 samples per world, queue_full on 51/52, 131/132, 291/292). So a buffer upgrade would help only a little,
  consistent with the local +$5 to $13.
- **Calls inbound from peers were late in W2 (67% on time) and W3 (68%)**, but on time in W1 (96%) and W4 (100%). That cost about
  $170 (W2) and $280 (W3) in Calls home revenue and pulled Zoom q to 0.83 and 0.73. W2 matches its crossing outage (7.8-9.4 s);
  W3 had no crossing outage, but sector-mate 14 had no peering with us and AS 16's link failed. **Needs the replay to explain.**
- **Trading** was 0% on time via the Tier-1 (64 ms against a 30 ms target, as expected) and 10-33% inbound via peers; Jane Street q
  was 0.09-0.20 everywhere, but our share still came to $173-361 because our sector-mates did no better.
- **The home-Tier-1 filter did not run**: our home Web/Video still left via the Tier-1. Either build 11101941 predates it, or the
  live prefix layout did not match its strict check and it disabled itself. Check before relying on it in Round 2.
- A few `policy` drops at other ASes (18, 19, 3, 32): traffic sent to a neighbour for a destination it did not announce. Small.

## What to do for Round 2 (cutoff Thu Nov 12, 10:00)

1. **Sign the missing peerings** (table above), sector-mate 14 in W3 first. Offers to AI seats can be signed 8:00-9:00 CT.
2. **Repair crew is worth more than the local tests suggested**: failures hit our AS often. Bid in worlds where credits have no better use.
3. **Find out why inbound Calls were late in W2 and W3** from the replay (download by hand): which path, and whether a crossing outage or a peer's routing caused it.
4. **Decide on the home-Tier-1 filter** with a local test, and confirm which build is uploaded.
5. Keep the W4 transit customer (AS 19); its transit traffic was 96-98% on time.
