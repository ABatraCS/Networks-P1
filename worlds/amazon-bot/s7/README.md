# Amazon bot: fixed-S7 matched variants

See the [root README](../README.md) for evidence, interpretation, model limits, and reproduction.

These worlds preserve the original IPs, seeds, rates, schedules, peer placements, and labels. Only Amazon-group apps and candidate sender apps (including the wrong-prefix candidate) move to switch 7; the receive-only Amazon host moves too. Unrelated apps and peers stay in place. This models the observed truth-run attachment, while the root suite remains a separate randomized-placement portability challenge. `answers.json` contains the same 16 boolean cases; `exploratory.json` contains the same 6 null-label ambiguous cases.

| World | Expected | Exact condition / rationale |
|---|---|---|
| [yes-reference](yes-reference.toml) | YES | A 200-byte TCP host in the shoppers /24 sends continuously at 47 packets/s. |
| [yes-shuffled](yes-shuffled.toml) | YES | Same behavior with independently shuffled IPs, app order, switches, and seed. |
| [yes-slower](yes-slower.toml) | YES | Continuous Amazon host at 30 packets/s; shoppers still have repeated quiet periods. |
| [yes-faster](yes-faster.toml) | YES | Continuous Amazon host at 70 packets/s; no exact truth-run rate assumption. |
| [yes-shifted-shoppers](yes-shifted-shoppers.toml) | YES | Shopper bursts are offset by 3 seconds; the small host continues through every shopper gap. |
| [yes-second-amazon](yes-second-amazon.toml) | YES | The steady host belongs to the second of two Amazon /24s, not the first. |
| [yes-two-bots](yes-two-bots.toml) | YES | Both Amazon /24s contain a continuously sending 200-byte TCP host. |
| [no-ordinary-only](no-ordinary-only.toml) | NO | Only ordinary bursty Amazon traffic; steady Netflix, UDP games, and unrelated small TCP remain. |
| [no-receive-only-host](no-receive-only-host.toml) | NO | A small-prefix host exists inside Amazon but is only a receiver, never a data sender. |
| [no-extra-large-shoppers](no-extra-large-shoppers.toml) | NO | More ordinary 1000-byte shoppers join Amazon with the same on/off schedule. |
| [near-small-bursty](near-small-bursty.toml) | NO | The small TCP host follows 8-second on/off cycles; it is not continuous. |
| [near-small-anti-phase](near-small-anti-phase.toml) | NO | The small host sends only while ordinary shoppers are quiet, then stops during their bursts. |
| [near-wrong-prefix-same-switch](near-wrong-prefix-same-switch.toml) | NO | A continuous small TCP host shares the Amazon source switch but belongs to a different /24. |
| [near-two-alternating-hosts](near-two-alternating-hosts.toml) | NO | Two small hosts alternate 8-second bursts; their combined traffic is constant but neither host is. |
| [near-staggered-ordinary-population](near-staggered-ordinary-population.toml) | NO | Four multi-host ordinary shopper populations alternate 8-second bursts at offsets 0, 4, 8, and 12 seconds; aggregate traffic never stops, but every individual host has repeated gaps. |
| [near-small-long-pause](near-small-long-pause.toml) | NO | The small host has a deliberate 12-second pause in the middle of the run. |
| [explore-udp](explore-udp.toml) | AMBIGUOUS | Continuous Amazon host uses UDP: truth evidence is TCP, but the supplied hypothesis does not specify protocol. |
| [explore-large-packets](explore-large-packets.toml) | AMBIGUOUS | Continuous Amazon host sends 1000-byte TCP: unclear whether the egg requires the observed small-packet fingerprint. |
| [explore-late-start](explore-late-start.toml) | AMBIGUOUS | The small host starts at 15 seconds then stays constant: required duration is unpublished. |
| [explore-same-shopper-host](explore-same-shopper-host.toml) | AMBIGUOUS | A normal shopper host also emits constant small TCP through a side_flow plant; no distinct bot address. |
| [explore-subsecond-gaps](explore-subsecond-gaps.toml) | AMBIGUOUS | Small host alternates 900 ms on / 100 ms off: continuity tolerance is unspecified. |
| [explore-entire-amazon-steady](explore-entire-amazon-steady.toml) | AMBIGUOUS | Every ordinary Amazon shopper sends continuously; no distinct small host or burst fingerprint remains. |
