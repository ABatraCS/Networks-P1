# Truth run 1: what the log shows

Read from `team.log` and `customers.txt` here with
`examples/our_logger/target/release/print team.log --names customers.txt --detail`,
plus small scripts over the records. The run's switch.wasm was built at
46718ba, with S7 as the logging switch.

## Caveat: most senders are untracked

The logger counts at most 15 customers, the first 15 of the start-up
list, which is in address order. The cut fell at 10.28.6.0, so
everything above it shares customer 0, "unknown", and gets no counters
of its own:
- Home users, Fastly, Akamai, Akamai users;
- both Amazon (shoppers), Amazon (Prime member);
- Cloudflare, Steam, Dropbox (10.30), Cam-A, both Fortnite;
- Ledger, Sync (10.45), Offsite;
- and Login (10.11.92), which was not in the list at all.

These can be placed by switch, and by PAIRS addresses, but not by name.

## Likely eggs

| What | Evidence | Reads as |
|---|---|---|
| **S5 down, 30.9 to 36.0 s** | S0, S6 and S10 all go SILENT toward S5 at 30.9 s; their keepalive counts from S5 fall from 9-10 to 0. S5's TRAFFIC for 30-34 s never arrives. All of them, and S5, hear again at 36.0-36.1 s. Zoom reroutes S0 S1 S6 S11 S10 from 31 to 35 s | A whole switch fails and comes back |
| **Links 0-1 and 10-11 down, 21.9 to 30.0 s** | Both ends of both links go SILENT at 21.9 s, and hear again at 30.0 s and 30.1 s | Two links fail together for 8 s, then recover |
| **Link 1-6 flapping, 5.9 to 19.6 s** | 4 silences of 1,702 ms each, at both ends. MINTTL shows nothing crossing 1-6 in the 7, 11, 15 and 19 s windows | A link that flaps every ~4 s, then settles |
| **Cam-B losing 2/3 on an idle hop** | Cam-B (S6 to a host at S7, one hop) sends 123 pkt/s of 1,000 B and gets exactly 40/s delivered, every second; its acks agree. S6's port toward S7 refuses 84 customer packets every second. Yet S6-S7 is 10 Mbit/s and carries a flat 1.57 Mbit/s (16%). That's Cam-A (untracked, also S6 to S7, 156 pkt/s = 1.25 Mbit/s, apparently all delivered) plus Cam-B's 40/s | Not a capacity cap, which would hurt both cameras. More likely a shallow output queue on S6 to S7 (`[[harness.queue]]`) with Cam-B sending in bursts, so each burst overflows it. A per-second log can't show the bursts, so this is the best fit, not proof |
| **Traceroute from a host at S4** | Packets arrive with TTL 0 all run: from S4's host, at S3 from S4, at S2 from S3, at S7 from S2 | Packets sent with TTL 1, 2, 3 ... (`ttl_ladder`) |
| **UDP flood from S2, 15 to 29 s** | Untracked UDP into the network at S2 jumps from ~275 to ~2,275 pkt/s for exactly 15 s, at ~60-90 B a packet. S2 holds Home users (155 hosts), Akamai users and Cloudflare users | A burst or DDoS-style flood, likely the Home users swarm |
| **A sender at S8 stops at 18 s** | Untracked TCP at S8, 25 pkt/s of 100 B, from 0 to 17 s, then zero to the end. PAIRS puts Login hosts at S7 and S8 | A customer going quiet for good, probably Login (10.11.92) |
| **A beacon from 20 s** | +41 TCP packets into S1 at 20, 24, 28, 32 and 36 s, with matching acks into S6 | Periodic beaconing that starts partway through |

## Probably background, not eggs

- **Fastly and Home users.** 155 Home users hosts (S2) each open one
  connection to Fastly at 0-3 s, and Fastly's one host (S7) opens 98
  back, its replies. That's one server with many clients. Watch out: by
  fan-out alone it looks like a scan (98 destinations within 3 s), so
  check that the egg 23 detector doesn't call it one.
- **Periodic senders.**
  - S11 is 2 s on, 4 s off, all run.
  - S7's untracked TCP repeats a 16 s step cycle, the top step at 12-15
    and 28-31 s (+1,060 pkt/s), likely the Amazon shopper hosts at S7.
- **Akamai users and Akamai.** About 1 new connection a second all
  run, users moving between 31 Akamai servers.
- **Amazon (shoppers).** 82 hosts at S7, one connection each, in bursts
  at 0-1 s and 4-5 s.
- **Netflix live.** One host to 12 viewers, at start.

## Artifacts of our logger

- **S7's ports flapping, 79 silences.** S7, the logging switch, keeps
  "losing" S6, S8 and S12: 25, 24 and 30 silences, some as short as
  2 ms.
  - It's one-sided: those switches hear S7 at 10/10 a second, and S7
    hears S2 at 10/10.
  - It isn't congestion: S8 to S7 carries 0.03 Mbit/s, and S12 to S7
    0.14.
  - S7's controller is over its 80 events/s. It takes a report copy
    from every flood, and its 12 host ports' servers punt their new
    connections.
  - These are not link events.
- **Smaller silences:**
  - S8 hearing S13 (1.2 s at 24.2 s, one end, while S12 to S13 drops
    2,361 packets);
  - S2 hearing S7 (twice, 0.4 s, in the opening burst).
- **The routes section for "unknown"** merges many senders' port
  sets. Its paths, splits and loops are not real paths.
- **The link-load rebuild** spreads drops over everyone on a port, so
  Cam-B's delivery is overestimated (3,785 KB rebuilt, against 1,671 KB
  measured).
- **The log filled** (64,509 B). LATENCY got 233 records, all even
  windows (~40%).
- **Lost TRAFFIC seconds:** S5 30-34 (its outage), S10 38, and S12 3.

## For the next truth run

- **Track all senders.** About 35 customers, not 15.
- **Ease S7's event budget.** Fewer report copies into the logging
  switch, so its keepalives aren't lost.
