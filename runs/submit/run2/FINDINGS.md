# Truth run 2: egg candidates

Read from `team.log` and `customers.txt` here with
`examples/our_logger/target/release/print team.log --names customers.txt --detail`,
plus small scripts over the per-second endpoint traffic table. Run 1's
notes are in `submissions/run1/FINDINGS.md`.

**Where we stand:**
- **Won:** 7 of 20 eggs, 68 of 200 points.
  - Egg 10, The shuffle (Traffic).
  - Egg 14, The one-way slow link (Link).
  - Egg 15, The breathing link (Link).
  - Egg 17, The hung server (Failure).
  - Egg 18, The flapping link (Failure).
  - Egg 19, SRLG (Failure).
  - Egg 20, The rebooting switch (Failure).
- **Claims used:** 9 of 30.

**Confidence:**
- **High:** seen directly, in records that agree.
- **Medium:** seen directly, but the cause is inferred.
- **Low:** a pattern that could just as well be an artifact or normal
  behaviour.

Every egg is present in all three truth runs. A candidate that also
shows in run 1, at the same time, is more likely real.

**"Unknown" in the printout:**
- **What it is:** traffic to or from addresses outside the 30 contract
  ranges, i.e. the customers' peers.
- **How it gets there:** the logger keeps such addresses as exact /32s
  in a small per-switch table. 52 fit (c31-c82). The rest collided and
  were summed into "unknown", with their addresses lost.
- **What it holds in run 2:**
  - ~169 pkt/s of ~1000 B TCP sent at S7, most likely Cloudflare
    servers (c35 and c36 receive requests but show no sends).
  - The flood's receiver (candidate 3).
  - ACKs sent by peers at S7, S8 and S12.

## Candidates, best first

| # | Candidate | Evidence in run 2 | Confidence | Likely mechanism / category | Records a detector needs |
|---|---|---|---|---|---|
| 1 | **Login at S8 stops sending at 18 s** (egg 32). **Won: egg 17, The hung server** (claim 9) | c58 (10.11.92.98, in Login's 10.11.92.0/24, at S8) sends unnumbered TCP, 31 pkt/s of 100 B, from 0 to 17 s, then 0 from 18 s on. Per claim 9, it keeps receiving data and sending ACKs. The other Login (10.22.59, at S7) keeps its 31/s all run. In run 1 it was 25 pkt/s, also stopping at 18 s | High | Failure: the app stops sending while its host stays up | Per-address traffic at S8: five active seconds, then six silent ones with reverse data and ACKs still flowing (`egg32_login_stop`) |
| 2 | **Shallow queue on S6 to S7** (egg 29/33, #25). **Claimed as egg 29 (claim 11): no egg** | S6 port 2 drops 4,699 (~114/s). Cam-A sends 6,786 and gets 2,122 through (about 1/3); in run 1 it was Cam-B. Keepalive p99 for S6 to S7 is exactly 15.05 ms in every other window (~18 packets queued ahead). S7's early silences toward S6 fit keepalives dropped in that queue | High that it happens; Medium on the cause | `[[harness.queue]]` on S6 to S7 plus bursty cameras. Not wire loss: these drops appear in DROPS, and wire loss would not. Link | DROPS on S6 port 2 + LATENCY p99, with CAPACITY flat at 10. Reword the drafted "lossy hop" claim as a shallow queue |
| 3 | **Home users' UDP flood, 15 to 29 s** (egg 31). **Won: egg 11, Cloudflare DDoS** (claim 17) | 64 B UDP at ~2,500 pkt/s, 15 to 29 s; ~2,275 pkt/s at the same times in run 1. Home users send 37,504; 37,499 arrive at an address the logger couldn't keep ("unknown"). UDP receives fall into unknown; the [fallback-table audit](FASTLY_MAP_AUDIT.md) shows Fastly's .8 would also be classified unknown for UDP, so its absence under c44 does not identify or exclude the destination | High that it happens; Medium that it is an egg | `side_flow` with start and stop. Traffic | Ingress TRAFFIC for Home users' range only, by size and class: the receiver can't be keyed on. C7 keyed on all UDP into S2 and won nothing; claim 17 counted UDP per destination at S7's host ports, with 8 source slots, and won |
| 4 | **Keepalives silent in one direction, 0.1 to 5.7 s** | S7 doesn't hear S8 and S12 at 0.1 to 3.3 s and 4.1 to 5.6 s. S2 doesn't hear S1 at 0.8 to 3.2 s, or S7 at 0.9 to 2.5 s and 1.7 to 3.2 s. Only one end of each link is silent, and data keep flowing | Low-Medium | `[[harness.keepalive_gap]]` (the handout: "An incident may silence one direction's keepalives for a while"). Failure | SILENT/HEARD at one end only, with TRAFFIC still crossing the link. First check whether run 1 shows the same gaps at the same times; if not, they are startup artifacts |
| 5 | **A split at S7 that ends at 18 s** | "Unknown data from S7" splits S7 S2 host / S7 host until 18 s, then takes only S7 S2 host. The same second c58 stops. "Unknown" sums every address that collided at a switch, so this may be two different senders, one of which stops at 18 s | Low | A route split or a side effect of candidate 1 | ROUTES (truth only) |
| 6 | **13 to 14 slow both ways** | 25.05 to 25.59 ms keepalive p99 in each direction, every window | Low for a separate egg | C8 targeted this and won The shuffle. Most likely it is the shuffle's slow branch: Ledger splits S9 S8 S13 / S9 S14 S13 | LATENCY p1 per direction |

## Ruled out in run 2

- **Other link delays:** only S2 to S1 (30.05 ms, egg 14, won) and
  13 to 14.
- **Queueing delay:** S12 to S13 swings 1 to 80 ms (the breathing link,
  won). S7 to S12 rises to 3 ms during Steam's bursts at 12 to 15 s and
  28 to 31 s.
- **Wire loss on tracked flows:** every sender/receiver pair balances
  apart from counted drops and the S5 outage.
- **Pauses:** none beyond known on/off patterns:
  - Netflix live, Amazon shoppers.
  - Dropbox, Dropbox-2.
  - The Fortnite player's cycle.
  - Sync (starts at 19 s).
  - Steam's 16 s cycle.
- **Scans:** none. The new-pair bursts at 0 to 2 s are Fastly's acks to
  Home users' 155 hosts, plus the shoppers' hosts at 0 s and 4 s.
- **Capacity changes:** none other than 12 to 13.
- **Route detours and loops:** none other than the S5 reboot and the
  1 to 6 flap.
- **Low TTL:** only Mapper (c10). C3 already showed that is normal.
- **Carved-out /32s:** Netflix live, Amazon Prime member and the
  Fortnite player sit on the same switch as their parent /24.

## Gaps

**No Customer egg found.** Customer is the only category with nothing
won, and nothing in run 2 points to one. The likely mechanisms either
can't be seen by the current logger, or weren't found:
- **Not visible:** `echo` (every packet sent twice; Vault was doing
  it, won later as egg 8, claim 18), `ttl_start`, and an unresponsive
  sender (`law`). Cam-A doesn't back off despite losing
  2/3, but cameras may be fixed-rate by design.
- **Not found:** a pause.

**Logger additions for run 3:**
- **Per-flow repeated-seq counter:** reveals `echo`.
- **Keepalive count per directed link per window:** shows wire loss on
  links that carry no tracked flow.
- **Data-flowing flag on each one-sided silence:** separates a
  `keepalive_gap` from a link that is down.
