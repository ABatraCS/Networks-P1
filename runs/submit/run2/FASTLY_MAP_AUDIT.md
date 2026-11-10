# Run 2: would UDP to Fastly have retained its identity?

**No.** Reconstructing the relevant S7 fallback bucket from the recorded keys
and host-port constraints shows that UDP to `10.50.151.8` would have been
counted as unknown. This is stronger than merely observing that collisions
are possible. It does **not** recover the actual flood destination.

## Evidence and reconstruction

- Fully decoded all 50,490 bytes / 2,347 records of `team.log`.
- The initial customer map contains 30 ranges; Fastly is not among them.
  Its later dictionary ID 44 therefore reflects fallback-key allocation.
- S7's capacity record lists four switch ports and host ports 100 through 111.
- S7 records 57 distinct resolved fallback `(IPv4, class)` keys, across seven
  peer ranges. Their first nonzero samples constrain when they were allocated.
- The source at archived commit `3994ac8` hashes an endpoint as:

  ```text
  key = 16 * IPv4 + class_code + 1
  bucket = (key + port_field) & 124
  probe bucket, bucket+1, bucket+2
  ```

  For received TCP, `class_code = 9`; for received UDP, `class_code = 10`.
  For host egress, `port_field = physical_host_port + 1`. Failed probes leave
  the endpoint unresolved. Allocated keys are never evicted or reset.

The log omits physical slot indices and most host-port bindings. I enumerated
port assignments, rejecting any assignment requiring more than three recorded
keys in a bucket. Without startup order there are 33,928 compatible assignments,
so the key set alone cannot settle this question.

The startup self-pair records add an ordering constraint. In the supplied
simulator, apps are added, scheduled, and assigned host ports in declaration
order; equal-time events preserve sequence order and the host links use the
same configuration. Recorded announcements are thus a subsequence of host-port
order even when some announcement punts are lost. S7's recorded order is:

1. Amazon Prime member
2. Fastly
3. Cloudflare
4. Akamai
5. Amazon shoppers (10.29.156/24)
6. Cam-A's peer
7. Cam-B's peer
8. Steam
9. Login
10. Amazon shoppers (10.34.207/24)

Mapper's target and Vault's peer have recorded zero-byte local announcements
but no corresponding self-pair punt. Inserting those two apps into the ten
observed positions gives 132 possible layouts. Only **three** also satisfy all
57 recorded-key capacity constraints.

All three put Fastly on port **101**, Cloudflare on **102**, and Mapper's target
on **111**. Vault's peer can be on 108, 109, or 110; this ambiguity does not
change the bucket below. The full table and within-bucket insertion order
cannot be uniquely reconstructed.

## The decisive bucket

All three compatible layouts give this same occupied bucket, base index 112:

| Recorded key | Packed key | First recorded second |
|---|---:|---:|
| Vault peer 10.26.92.208, sent unnumbered other / startup announcement | `0xa1a5cd05` | 0 |
| Cloudflare 10.28.45.24, received TCP | `0xa1c2d18a` | 0 |
| Fastly 10.50.151.8, received TCP | `0xa329708a` | 0 |

UDP received at Fastly would use key `0xa329708b`:

```text
(0xa329708b + 102) & 124 = 112
```

Every usable slot (112, 113, 114) is already occupied by the end of second 0.
Their exact order is immaterial. Slot 115 is alignment padding and is not probed.
The UDP burst begins around the 15-second boundary, long after this bucket fills.

The Vault startup announcement is zero **bytes**, but one **packet**. It consumes
a permanent fallback entry even though the announcement terminates locally.

## Verification against the submitted WASM

Loaded `runs/submit/run2/switch.wasm` itself, supplied its logged 30-range
contract and S7 ports, and executed its generated eight-stage TinyVM program.
SHA-256: `1d10760d2533d905675d2b6f085c4ffbb4b2626f19c66bd6cda76621ae7995dc`.

Seeded just this bucket with the three recorded keys and injected a 64-byte UDP
packet to `10.50.151.8`, exiting host port 101. Tested all six permutations of
the resident keys:

- Full bucket: all six cases incremented the unknown received-UDP counter.
- One freed slot: all six controls allocated the UDP key and retained the IP.

This is a counterfactual replay using the reconstructed bucket, not a replay of
the hidden server's packet stream. The port reconstruction relies on the supplied
simulator's documented app/announcement ordering matching the server.

## Correct interpretation

Zero UDP under Fastly's named ID does **not** exclude Fastly as the flood target.
In this reconstructed state, UDP to its known `.8` address is guaranteed to lose
its identity. The 37,499 received UDP packets in the unknown S7 bucket remain
consistent with that destination, but this audit does not prove they went there
or determine whether the actual flood had one destination or several.

Native probe source and output: `/tmp/run2-fastly-probe/`.
Key extraction, enumeration scripts, and JSON results: `/tmp/run2-fastly-audit/`.

## Other affected traffic classes

Extended the reconstruction beyond Fastly. These specific lookups hit full
buckets in every compatible S7 layout. Their blocking resident keys were all
recorded in second 0. Sent TCP below refers to the unnumbered TCP class used
by the observed server response streams; the numbered TCP class has a separate
key and must not be assumed to behave identically.

| Switch | Endpoint | Lookup that loses identity | Bucket |
|---|---|---|---:|
| S7 | Cloudflare 10.28.45.24 | Sent TCP | 108 |
| S7 | Cloudflare 10.28.45.79 and .215 | Sent TCP | 92 |
| S7 | Cloudflare 10.28.45.215 | Received TCP | 96 |
| S7 | Cam-A peer 10.59.113.214 | Sent numbered ACK | 76 |
| S7 | Vault peer 10.26.92.208 | Sent numbered ACK | 112 |
| S7 | Akamai 10.41.47.224 | Sent numbered ACK | 104 |
| S7 | Akamai 10.41.47.224 | Sent TCP | 108 |
| S7 | Akamai 10.41.47.224 | Received TCP | 112 |
| S7 | Akamai 10.41.47.246 | Sent TCP | 76 |
| S12 | Amazon shoppers' peer 10.27.6.3 | Sent numbered ACK | 28 |
| S12 | Dropbox peer 10.62.20.229 | Sent numbered ACK | 56 |

S12 has seven host ports, 100..106, and all seven startup self-pairs. Their
order directly identifies the two affected peers' ports as 104 and 102.
The 18 resolved fallback keys at S12 fit that layout. Bucket 28 contains the
Amazon peer's announcement plus Steam peer 10.40.113.187's announcement and
numbered ACK key. Bucket 56 contains Amazon peer 10.36.149.85's announcement
and numbered ACK key plus Dropbox peer 10.62.20.229's announcement.

The extended archived-WASM probe passed **384 cases**, covering the S7 layout
ambiguities, all six permutations of each bucket's three occupants, and controls
with one slot freed. Exact endpoints and protocol classes were tested through
the submitted program's generated data plane; all full-bucket cases incremented
the correct unknown counter, and every free-slot control retained identity.
Output: `/tmp/run2-fastly-probe/other-result.txt`.

### What the log actually labels unknown

These are whole-run held-counter estimates, not exact recovered per-endpoint
counts. New-connection cells are excluded.

| Switch | Traffic class | Packets | Bytes |
|---|---|---:|---:|
| S7 | Sent unnumbered TCP | 6,590 | 6,450,800 |
| S7 | Sent numbered ACK | 7,499 | 299,960 |
| S7 | Received TCP | 2,311 | 265,925 |
| S7 | Received UDP | 37,499 | 2,399,936 |
| S12 | Sent numbered ACK | 5,925 | 237,000 |
| S8 | Sent unnumbered ACK, startup only | 1 | 40 |

The table reconstruction explains concrete ways these normal streams lose
identity. It does not uniquely partition those aggregate counts back into
individual flows. In particular, TCP identity retained for an address does not
establish that its ACK or UDP identity was retained.
