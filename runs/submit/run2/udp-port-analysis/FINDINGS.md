# UDP burst: rate matching across ports

Read-only analysis of both archived truth logs, November 6, 2026.
Both logs decode completely: run1 64,509 bytes; run2 50,490 bytes.

**The timed UDP burst matches Home users -> S2 p2 -> S7 p0 -> S7
host p101, the reconstructed Fastly attachment.** This combines raw link
byte rates, endpoint UDP counters, and source-keyed forwarding masks.
It does not establish an exact UDP destination IP or transport port,
how many individual UDP senders participated, or a successful DDoS.

## Compare every incoming S7 switch port

These are raw all-protocol byte rates, excluding logger reports, not UDP-only
port counters. Decimal kB/s; before = seconds 10-14, during = 15-29,
after = 30-34. All these seconds are recorded.

| S7 ingress | Neighbour | Before kB/s | During kB/s | After kB/s | Increase over mean before/after |
|---|---|---:|---:|---:|---:|
| p0 | S2 | 129.119 | 289.055 | 129.040 | **159.975 kB/s** |
| p1 | S6 | 204.000 | 217.600 | 204.000 | 13.600 kB/s |
| p2 | S8 | 6.248 | 3.752 | 3.120 | -0.932 kB/s |
| p3 | S12 | 33.072 | 18.451 | 25.736 | -10.953 kB/s |

The burst is 2,500 packets/s * 64 bytes = **160,000 bytes/s**, or
**1.28 Mbit/s**. S7 p0's measured increase differs by only 24.8 bytes/s
(0.0155%). The other ports do not show the same 15-30 second step.
The comparison script also ranks every inter-switch port with complete
coverage for these windows; S7 p0 has the largest increase in both runs.

Subtracting S7's unknown-destination UDP byte counter from raw S7 p0 bytes
removes the step: the remainder stays between **128,263 and 129,882 B/s**
throughout all 39 reported seconds. This is a stronger match than merely
observing two simultaneous increases.

## Source and receiving UDP match

| Counter | Before burst | Seconds 15-29 | Whole recorded run |
|---|---|---|---:|
| Home users at S2, sent UDP | 0 through bin 13; 4 packets in bin 14 | 2,500 packets/s | 37,504 packets |
| Unknown local destination at S7, offered UDP | 0 through bin 13; 3 packets in bin 14 | 2,499-2,500 packets/s | 37,499 packets |

Both become zero at bin 30. Endpoint values are explicit/held estimates:
the five-packet total difference is **not a measured loss count**. Receive
means offered to host egress, before its queue, not confirmed application
delivery. S7's other identified UDP recipient, Mapper's target, stays near
15 packets/s and does not resemble this burst.

Run1 independently shows the same window at the lower rate: S7's unresolved
UDP receiver has **30,000 packets**, approximately 2,000 packets/s * 64 B.
S7 p0 increases by **127,821 B/s**, close to the expected 128,000 B/s.
Subtracting that UDP traffic leaves 102,636-104,163 B/s. Run1's source is
unresolved and its traffic attribution differs, so use run2 for Home-user
identity. The burst rate scales by 1.25 between the runs.

## Distinguish the destination host ports

These logs contain no tag-16 per-host-port traffic records. Named endpoint
counters can also lose identities through exact-key hash collisions, so
zero named UDP at Fastly or Cloudflare is not a reliable exclusion.

The independent ROUTES records retain the original sender identity:

| Source customer | S2 data egress mask | S7 data egress mask | Meaning |
|---|---:|---:|---|
| Home users, c28 | 8 | **64** | S2 switch p2 -> S7 host **p101** |
| Cloudflare users, c15 | 8 | 128 | S2 switch p2 -> S7 host p102 or higher |
| Akamai users, c26 | 8 | 128 | S2 switch p2 -> S7 host p102 or higher |

The Home-user masks remain the same at seconds 0/10/20/30, with no reported
intervening change. Masks combine all data protocols. A Home-user UDP packet
going to another S7 host port would add/change a bit, even while its TCP
continued toward p101. Bit 6 uniquely identifies p101; bit 7 groups p102
and higher and must not be read as a unique p102 assignment.

Re-running the host-port reconstruction finds 57 resolved fallback keys.
The recorded startup announcement order permits 132 layouts; the three-way
hash bucket constraints leave three. All three place **Fastly on p101,
Cloudflare on p102, and Akamai on p103**. This depends on the supplied
simulator's app/announcement scheduling matching the hidden run. The layouts
are saved in `summary.json`. See `../FASTLY_MAP_AUDIT.md` for the earlier
archived-WASM collision probe; this analysis reruns the layout enumeration,
not that WASM probe.

Thus the rate match reaches S7, and the forwarding mask selects Fastly's
attachment. It does not prove every UDP packet addressed Fastly's known
`10.50.151.8` rather than another IP served by the same host attachment.

## Is there evidence of denial of service?

There is a sharply timed, sustained UDP burst directed at the Fastly
attachment. Its origin and destination are more specific evidence than the
previous broad S2 UDP observation. But the ordinary service counters remain
steady across the comparison windows:

- Fastly receives 86 TCP requests/s, sends 86 TCP responses/s and 86 request
  ACKs/s before, during, and after the burst.
- Cloudflare users send 438 TCP requests/s and receive 438 responses/s and
  438 request ACKs/s in all three windows.
- No customer or report drop records occur at S2 or S7. The S7 port capacities
  are 10 Mbit/s; the burst adds 1.28 Mbit/s.

This supports a flood-like traffic event, but does not demonstrate service
failure, congestion, malicious intent, or a hidden egg. The source /24
aggregate does not establish that the UDP traffic is distributed across
multiple hosts.

## Reproduce and inspect

```
python3 runs/submit/run2/udp-port-analysis/analyze.py
```

- `udp-port-match.png` / `.svg`: all S7 ingress ports, matching UDP series,
  and remaining p0 bytes after subtraction.
- `port-bytes.csv`: raw per-second inter-switch port bytes, both runs.
- `udp-endpoints.csv`: UDP endpoint counters, with explicit/held labels.
- `summary.json`: hashes, coverage, all-port ranking, routes and candidate layouts.

Sources: `scripts/stress-check.py`, `examples/our_logger/src/lib.rs`
(LINKS ingress counter, route bit packing and change reporting), and
`examples/our_logger/src/addressed.rs` (local endpoint attribution and
fallback key allocation). No claim or production code was changed.
