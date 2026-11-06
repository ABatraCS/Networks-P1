# DDoS candidate — prepared, not submitted

Exact tested switch/detector pair for a distributed, small-UDP burst at S2.
No new claim was made and no egg win is established.

For one exact destination, require five consecutive seconds with >=8 source IPs
each sending >=5 packets/s, no source exceeding half the traffic, mean size
<=256 bytes, and rate >=4 times its lower-quartile baseline and >=500 packets/s
above it. All post-startup bins 1–38 must be known.

- **87/87 labeled simulations** at loads 1.0, 1.25, 1.5.
- **34/34 actual-WASM boundary/integrity checks**.
- **6/6 full-packet audits**.
- 4 native switch/detector tests and 2 detector-only tests passed.
- 12 exploratory/model outcomes remain unscored.
- Maximum valid log tested: 12,792 bytes; a full 256-pair table also passed.
- Bounded timer event with 16 worst-case drop ports: 3,732 bytes; maximum snapshot actions: 338 bytes.

The archived truth logs show the UDP burst but cannot prove its simultaneous
source distribution or concentration on one exact destination IP. A legitimate
UDP flash crowd with the same traffic shape also triggers. The rule is a local
hypothesis, not the hidden egg specification. See [requirements](REQUIREMENTS.md),
[implementation and limitations](../../../examples/ddos/README.md), and
[all worlds](../../../worlds/ddos/README.md).

`VALIDATION.json`, `RESULTS.txt`, `EVIDENCE.json`, and `BUILD-AND-CHECK.txt` preserve
the evidence. `SHA256SUMS` identifies the actual tested files.
Base commit: `06f2b9a529cad354d9b9792fc6a561dd99c2b51a`. Changes were uncommitted at packaging; `SOURCE.tar.gz`
and `SOURCE_SHA256SUMS` identify the exact source snapshot. Verify these source
hashes against archive members after the live tree changes.

Reproduce from the repository root: `make check-ddos`, then
`python3 scripts/analyze-ddos.py`. Packaging uses `python3 scripts/package-ddos.py`.
Never rebuild over a submitted pair or infer a server result from local tests.
