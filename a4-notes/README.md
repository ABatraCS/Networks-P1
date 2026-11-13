# a4-notes

Working notes for the A4 game (rules: the handouts in the repo root, numbers: `rules.json`).

| Note | What it is |
|---|---|
| [routing-policy.md](routing-policy.md) | Policy decision register: executable exceptions, evidence, validation, artifact and manual deployment status. |
| [worlds/seat-index.md](worlds/seat-index.md) | All 128 team/AS assignments from the four saved Worlds HTMLs; links to each world's agreements, offers and hardware. |
| [worlds/round2-links.md](worlds/round2-links.md) | Partial Round 2 agreement graph with inferred physical IXP/switch endpoints, including cross-ring links. |
| [worlds/cost-comparisons.md](worlds/cost-comparisons.md) | Transit prices/caps/refunds, hardware award-price comparisons, and observed W4 Round 1 meter costs. |
| [round-1-ledger-links.md](round-1-ledger-links.md) | Astra's complete signed-agreement/auction-award transcription of the local ledger PDF, joined to world seats. |
| [round-1-simulation.md](round-1-simulation.md) | Reconstructed Round 1 worlds, measured fit, uncertainty, missing inputs, and local run instructions. |
| [world-2-transit-plan.md](world-2-transit-plan.md) | World 2: value of the RedBull microwave and 123455 wire transit offers, break-even prices, Round 2 actions. |
| [round-1-review.md](round-1-review.md) | Round 1 scores, agreements in force, failures and drops from the website statements and logs; Round 2 actions. |
| [round-1-burndown-list.md](round-1-burndown-list.md) | Completed feature integration, remaining validation and submission tasks, and optional A2 adaptations. |
| [lanlords-w1-route-swap.md](lanlords-w1-route-swap.md) | W1 deal with LAN Lords (AS 10): paid peering plus a coded route swap (their sector 3 for our sector 0), per-customer value, settlement cases, failover check. |
| [findings.md](findings.md) | Karmanyaah's findings on routing, packet tags, injection limits, traffic economics, and Tier-1 costs. |
| [logging.md](logging.md) | What A4 replays record by default, and how to write our own records into them. |
| [log-design.md](log-design.md) | What goes in our 64 KiB log versus what we take from the replay. |
| [log-v3-spec.md](log-v3-spec.md) | Implementation spec for diary format 3 and the ranked list of what to log next. |
| [diary-dry-run.md](diary-dry-run.md) | Manual website checklist: confirm our switch diary downloads and decodes. |
| [log-plan.md](log-plan.md) | Plan for turning each round's replay, log and statements into business and switch decisions. |
| [hardware-strategy.md](hardware-strategy.md) | Measured value of each Auction 1 item, credit timeline, joint bids, specializations, and peering everyone vs selectively. Sims: [hardware-sims/](hardware-sims/). Page: https://claude.ai/artifact/1BKik6Q5XnXAewgdg8aW2j (private; source [hardware-strategy.html](hardware-strategy.html)) |
| [microwave-map/](microwave-map/README.md) | Interactive map: for any origin and destination, is a fixed microwave link faster than going around the ring? Live page: https://claude.ai/artifact/7aeasxNvKAFwkRHqbzhphK (private; share from the page's Share menu) |
| [agreement-dashboard/](agreement-dashboard/build.py) | Per-world reachability and latency board with a checkbox for every signed, pending and possible agreement. `build.py` regenerates `page.html` from `template.html`, `worlds/snapshots.json` and `worlds/round2-links.json`. Page: https://claude.ai/artifact/YSjxubz4Dy8pcAFTmafP97 (private) |
| [../tools/site/](../tools/site/server.py) | Localhost tools site (`make site`, port 8356): Money tab ranks dollar leaks per world and round from statements and readings, plus tabs for the other team pages. |
