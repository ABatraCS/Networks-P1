# Truth run 1: what the log shows, and what we could claim

Read from `team.log` and `customers.txt` here with
`examples/our_logger/target/release/print team.log --names customers.txt --detail`,
plus small scripts over the records. The switch.wasm was built at
46718ba: S7 logs, and it tracks 15 customers.

**Confidence:**
- **High:** seen directly, in two or more independent records that
  agree (e.g. both ends of a link, plus keepalive counts, plus traffic).
- **Medium:** seen directly, but the cause or the customer is inferred.
- **Low:** a pattern that could just as well be a customer's normal
  behaviour.

**"Is it an egg?"** is a separate question from "did it happen". The
hidden eggs aren't published, and the background customers have
periodic habits of their own.

## Potential claims

**Records a detector would read.**
- **The claim build today** (`logger-claim`: `switch` only) logs
  CUSTOMERS, ingress TRAFFIC, PAIRS, DROPS, CAPACITY, SILENT/HEARD and
  LATENCY (written last, so partial when the log is full).
- **Truth only:** LINKS, ROUTES, MINTTL and egress cells.
- A claim needing those needs a claim feature set that adds them (as
  the `delay` feature being added does for LINKS).

| # | Potential claim | Evidence in run 1 | Confidence it happened | Egg or background? | Records a detector needs | In the claim build today? |
|---|---|---|---|---|---|---|
| 1 | **A switch goes down and comes back** (S5, 30.9 to 36.0 s) | All three neighbours (S0, S6, S10) go SILENT toward S5 at 30.9 s, and hear it again at 36.0-36.1 s. Their keepalive counts from S5 fall from 9-10 to 0. S5's own TRAFFIC for 30-34 s never arrives, and S5 hears all its neighbours again at 36 s. Zoom reroutes around S5 from 31 to 35 s | High | Egg-like: nothing normal takes a switch out | SILENT/HEARD (all of a switch's links, both ends); LATENCY counts help | Yes |
| 2 | **Two links down together, then back** (0-1 and 10-11, 21.9 to 30.0 s) | Both ends of both links SILENT at 21.9 s, HEARD at 30.0 s and 30.1 s | High | **Won: egg 19, The shared risk link group (SRLG)** (claim-egg25, #22) | SILENT/HEARD both ends | `linkfail` claim feature (S1 logs) |
| 3 | **A flapping link** (1-6, 4 times between 5.9 and 19.6 s) | Both ends go SILENT for exactly 1,702 ms, 4 times. MINTTL shows nothing crossing 1-6 in the 7, 11, 15 and 19 s windows | High | **Won: egg 18, The flapping link** (claim-egg26, #23) | SILENT/HEARD both ends, counted | `linkfail` claim feature (S1 logs) |
| 4 | **Asymmetric delay** (link 1-2) | Minimum keepalive delay (p1, which is propagation, not queueing) is 2.05 ms from S1 to S2, but 30.05 ms from S2 to S1, in every window. Every other link reads ~0.55 ms | High | Egg-like (`LinkDelay` plant, one way) | LATENCY p1 per direction | Partly: LATENCY goes in last, and only even windows got in. The `delay` feature in progress targets this |
| 5 | **A periodic capacity drop** (12-13: ~4 Mbit/s for 4 s in every 8) | LINKS into S13 from S12 alternates ~9 Mbit/s and a flat 3.8-4.0 Mbit/s (3-6, 11-14, 19-22, 27-30, 35-38 s). S12's port toward S13 drops 80-400 packets a second, and S13's delay p99 rises to 63-80 ms, exactly in the flat phases. Backup and Dropbox-2 cross it; Backup loses 1.8 of 31.7 MB | High | **Won: egg 15, The breathing link** (claim-egg28, #24) | LINKS + DROPS (+ LATENCY p99) | `portstats` claim feature (S12 logs) |
| 6 | **One customer losing 2/3 on an idle hop** (Cam-B, S6 to S7) | Cam-B sends 123 pkt/s and gets exactly 40/s delivered, every second; its acks agree. S6's port toward S7 drops 84/s, yet the link carries a flat 1.57 Mbit/s of 10: Cam-A (untracked, the same hop, ~1.25 Mbit/s) seems to get through whole. S6 to S7 queueing peaks at 8.65 ms | High that it happens; Medium on the cause (a shallow queue plus a bursty sender is the best fit) | Egg-like | Ingress TRAFFIC + egress (or acks) + DROPS | Ingress, acks and DROPS yes; egress no (acks stand in for it) |
| 7 | **Login stops sending application data** (the second Login, 10.11.92, at S8, from 18 s) | Untracked TCP at S8, 25 pkt/s of 100 B, stops at 18 s and never resumes. The tracked Login (10.22.59) has exactly that profile and keeps going all run | High that a sender at S8 stopped; Medium-high that it is Login | **Won: egg 17, The hung server** (claim 9, claim-egg32-login) | Local-endpoint ingress TCP, egress TCP and locally sent ACKs | `login` claim feature (S8 logs); run 2 confirms reverse traffic remains alive |
| 8 | **A UDP flood** (from S2, 15 to 29 s) | Untracked UDP into the network at S2 jumps from ~275 to ~2,275 pkt/s for exactly 15 s, at ~60-90 B. PAIRS shows no matching new connections, so it goes to destinations already seen. S2 holds Home users (155 hosts), Akamai users and Cloudflare users; Cloudflare users is tracked and flat, so not it | High that it happened; Low on who | **Egg 11 · Traffic · Cloudflare DDoS** (claim 17, #32). The egg 31 claim (#20, all UDP into S2) won nothing | Ingress TRAFFIC by customer and class | Only as "unknown"; needs Home users and Akamai users tracked |
| 9 | **A scan / high fan-out** (Fastly to 98 Home users in 3 s; 155 Home users hosts to Fastly) | PAIRS shows the addresses | High that it happened | **Probably background:** one server and its many clients, at start. A false-positive risk for the egg 23 detector | PAIRS + TRAFFIC class 4 | Yes |
| 10 | **Traceroute / TTL probing** (Mapper, S4 to S7) | TTL 0 on arrival all run: from S4's host, then at S3, S2 and S7 along Mapper's path. 40% of Mapper's packets are never delivered | High | **Egg 7 · Traffic · The traceroute** (claim 10, #31). The egg 30 claim (#26, any low TTL at S4's host port) won nothing: too loose | MINTTL (or egress against ingress) | `traceroute` claim feature (S4 logs) |
| 11 | **Late start / periodic sync** (both Syncs from ~19 s, a 4 s rhythm) | The tracked Sync is silent 1-18 s, then on 2 s / off 2 s. The untracked Sync at S1 matches | High | **Background:** both instances do it | TRAFFIC | Yes |
| 12 | **On/off senders** (Dropbox and Dropbox-2 2 s on / 4 s off; untracked S11 2/4; S7's 16 s cycle; Netflix live dips every 4 s) | TRAFFIC per second | High | **Background**, as Amazon's 8 s on/off was in practice | TRAFFIC | Yes |
| 13 | **Long but symmetric delay** (13-14: 25 ms both ways) | p1 25.05 ms both directions, every window | High | **Won: egg 10, Traffic, The shuffle** (claim 8, claim-egg27, PR #19); the server name differs from our delay-based hypothesis | LATENCY p1 + LINKS + CAPACITY | `delay1314` claim feature (S14 logs) |
| 14 | **Steady connection churn** (Akamai users and Akamai, ~1 new connection a second, all run) | PAIRS | High | **Probably background** (users moving between 31 servers) | PAIRS | Yes |

## Artifacts of our logger, not eggs

- **S7's ports flapping, 79 silences.** S7, the logging switch, keeps
  "losing" S6, S8 and S12: 25, 24 and 30 silences, some 2 ms long.
  - It's one-sided: those switches hear S7 at 10/10 a second, and S7
    hears S2 at 10/10.
  - The links are nearly idle: S8 to S7 carries 0.03 Mbit/s.
  - S7's controller is over its 80 events/s, from a report copy per
    flood plus the punts from its 12 host ports' servers.
  - A both-ends silence rule (as egg 21's detector uses) ignores these.
- **Smaller one-sided silences:**
  - S8 hearing S13: 1.2 s at 24.2 s, while S12 to S13 is in a
    low-capacity phase (#5);
  - S2 hearing S7: twice, 0.4 s, in the opening burst.
- **Routes for "unknown"** merge many senders' port sets. Its paths,
  splits and loops are not real paths.
- **The link-load rebuild** spreads drops over everyone on a port, so
  it overestimates Cam-B's delivery (3,785 KB, against 1,671 KB
  measured).
- **Lost TRAFFIC seconds:** S5 30-34 (its outage, #1), S10 38, and
  S12 3.

## What this log can and can't answer

**Can be investigated further with this log:**
- **Every tracked customer** (the 15 in CUSTOMERS), per second and per
  class (other, TCP, UDP, acks):
  - packets and bytes in;
  - packets and bytes delivered (egress);
  - average packet size;
  - its route at every switch, and when it changed.
- **Link state:**
  - SILENT/HEARD at both ends of every link, to 1 ms;
  - keepalive counts and p1/p50/p99 delay per direction, for the
    even-second windows only (233 of 585 windows; the odd ones didn't
    fit).
- **Link load:** bytes into every switch port, every second (LINKS),
  against advertised capacity.
- **Loss:** packets refused at every output port, every second
  (DROPS), customer and report separately.
- **TTL:** the lowest TTL arriving on every port, every second
  (MINTTL); hop counts, loops and TTL probing.
- **New connections:** every new (source, destination) pair's
  addresses (PAIRS), any sender, tracked or not; the exact count per
  tracked customer.
- **Untracked senders as a group:** "unknown" per switch, class and
  second. A sender can be placed by its switch, and often named from
  PAIRS or a tracked twin, as for Login and Cam-A.

**Can't be answered from this log:**
- **Untracked customers individually.** That's 17 real senders,
  including Home users, Fastly, Akamai and its users, both Amazons,
  Cam-A, Steam and Fortnite. Their rates, classes, delivery and routes
  are merged into "unknown". This hides who sent the UDP flood (#8),
  and limits Login (#7) and Cam-A (#6) to inference.
- **Anything under a second.** Bursts, queue fill within a second,
  exact pause edges. Cam-B's burst explanation (#6) can't be
  confirmed.
- **Odd-second latency windows,** and any latency at all after 39 s.
- **Which flow a drop belonged to.** DROPS is per port, not per
  customer.
- **Routes per destination.** ROUTES is per customer, so a customer
  with several destinations shows the union of its ports.
- **Ports and payloads.** TCP/UDP port numbers aren't logged, so
  there's no telling services apart within a customer.
- **The world's settings.** Queue depths, link delays and capacities
  as configured. We see their effects, not the settings, so we can't
  tell a planted delay (#4) from a normal one (#13) except by
  comparing with other links.
- **Packets after the first per (source, destination) pair.** PAIRS
  records only the first, so a flood to known destinations (#8) shows
  in TRAFFIC, not PAIRS.
- **Seconds 39-40.** Never logged.

## For the next truth run

- **Track all senders** (~35 customers, not 15). Most of what we
  couldn't answer is an untracked customer.
- **Ease S7's event budget**, so its keepalives aren't lost: fewer
  report copies into the logging switch.
- **If a claim needs LINKS, MINTTL or egress** (#5, #10), it needs a
  claim feature set that includes them and still fits the 24 KB cap.


## Claim 9 confirmed: Login stop is egg 17 (2026-11-04)

The Nov 4 1:23pm Canvas reply supplied by the user awards **egg 17 · Failure ·
The hung server** for the new local egg-32 Login claim. Total: seven eggs,
68/200 points, 9/30 claims used (21 remaining). This resolves candidate 7.

Run 2 refined the anonymous run-1 S8 stop: Login ceases outbound TCP data
but continues receiving TCP and sending ACKs. The winning detector requires
five small-packet bidirectional active seconds, then at least six observed
terminal seconds with zero outbound TCP data and continuing reverse data
and local ACKs. It has no fixed IP address, stop time, or sequence-number
requirement. This supports application-data silence while the endpoint and
inbound path remain alive; the server names the egg The hung server.

Exact submitted pair and reply: `runs/submit/claim-egg32-login/`. The old
PR #21 is not the submitted implementation. Preserve the original hashes
and uncommitted-source provenance when integrating; do not rebuild over them.


## Claim 10 confirmed: Mapper's ladder is egg 7 (2026-11-04)

The reply the user pasted on Nov 4 awards **egg 7 · Traffic · The
traceroute** for the local egg-34 claim (#31). Total: eight eggs, 72/200
points, 10/30 claims used (20 remaining). This resolves candidate 10,
which claim 3 had called background.

The winning detector asks for the ladder itself at S4's host port: every
TTL 0-7 lit by UDP, 12-80 packets a second, at least 3 in 4 of them a
sender's next rung, in 35 or more of 39 seconds. Claim 3 said yes to any
TTL of 8 or under there in 15 windows, so it lost on near misses, not
because Mapper's probing was a habit.

Exact submitted pair and reply: `runs/submit/claim-egg34/`.


## Claim 17 confirmed: the UDP flood is egg 11 (2026-11-07)

The reply the user pasted on Nov 7 awards **egg 11 · Traffic · Cloudflare
DDoS** for the many-to-one flood claim (`examples/ddos_fanin`, #32).
Total: twelve eggs, 116/200 points, 17/30 claims used (13 remaining).
This resolves candidate 8.

The winning detector counts UDP that S7 sends out its host ports, by
destination (low 4 address bits) and source slot (low 4 bits). It asks
for one destination at 600 or more packets a second from 8 or more
slots, for 6 seconds. Claim 7 summed every UDP packet entering S2. The
rule is copied from another team's win, so which threshold mattered is
not known.

Exact submitted pair and reply: `runs/submit/claim-ddos-fanin/`.
