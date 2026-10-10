# Measuring switch-program builds

- Sweep one build over every practice world (`worlds/practice/a2p*.toml`) at loads 0.5 1 1.5 2 2.5:
  `examples/our_switch/measure/sweep.sh BUILD_NAME path/to/build.wasm [LOADS...]`
  (works from any cwd or worktree; `JOBS=8` changes parallelism, `SIM=` overrides the simulator,
  which defaults to the main checkout's `target/release/competitive_net_sim`).
- Results land in `examples/our_switch/measure/out/<BUILD_NAME>/<world>-x<load>.json` (score card) and `.txt` (text card).
- Compare builds as markdown (DESIGN.md §13/§14 shapes): `examples/our_switch/measure/compare.py BUILD...`;
  `compare.py --diff A B` shows only the runs that differ.
- `out/` is scratch and git-ignored; keep the wasm of each measured build in `wasm/` (`<name>-<commit>.wasm`) and add it with an explicit `git add`.
