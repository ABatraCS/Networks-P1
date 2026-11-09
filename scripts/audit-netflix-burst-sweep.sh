#!/usr/bin/env bash
# Audit the netflix_burst switch on every world of worlds/netflix-burst at
# loads 1.0, 1.25 and 1.5 against the full trace, printing one line per
# run: world, load, the audit's PASS line. Exits nonzero if any run fails.
# Run `make check-netflix-burst` first so the switch and audit are built.
#
#   scripts/audit-netflix-burst-sweep.sh > sweep.txt
set -euo pipefail
cd "$(dirname "$0")/.."
SIM=target/release/competitive_net_sim
SWITCH=examples/netflix_burst/target/switch/wasm32-unknown-unknown/release/netflix_burst.wasm
AUDIT=examples/netflix_burst/target/release/audit
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

audit_one() {
    set -euo pipefail
    local world=$1 load=$2 name result
    name=$(basename "$world" .toml)-$load
    "$SIM" run-world "$world" --load-scale "$load" --program "$SWITCH" \
        --team-log "$WORK/$name.log" --log "$WORK/$name.simlog" >/dev/null
    result=$("$AUDIT" "$WORK/$name.simlog")
    echo "$(basename "$world") $load $result"
    rm -f "$WORK/$name.simlog"
}
export -f audit_one
export SIM SWITCH AUDIT WORK

for world in worlds/netflix-burst/run*.toml; do
    for load in 1.0 1.25 1.5; do
        echo "$world $load"
    done
done | xargs -P "$(nproc)" -n 2 bash -c 'audit_one "$0" "$1"' | sort
