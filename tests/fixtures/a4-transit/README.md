# Transit test peers

This fixture runs the supplied A4 forwarding helper with two deliberately
different neighbour behaviors, selected by its configured AS:

- AS 3 exports only its own routes. Its customers do not receive routes to
  its peers; tests must observe that restriction instead of inventing reachability.
- AS 4 advertises the usual routes but drops received packets. A successful
  policy exchange is not a delivery guarantee, and a per-Mb transit bill can
  still charge for packets accepted at the provider border and subsequently lost.

Neither fixture implements our internal hello protocol. They only run inside
local tests and are not shared with other teams or uploaded to the game.

Run `make program`, then `cargo test --release --test a4_transit_realistic`.
Set `A4_SWITCH_WASM=/absolute/path/to/switch.wasm` to test another candidate.
The suite snapshots candidate bytes once, builds the supplied reference and
settlement programs plus this fixture, and saves worlds, replays, route inputs,
statements and settlement inputs under `target/a4-transit-realistic/<pid>-<timestamp>/`.
Each invocation creates a new directory and never replaces an earlier snapshot.
