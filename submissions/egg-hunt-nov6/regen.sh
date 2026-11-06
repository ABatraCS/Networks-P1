#!/usr/bin/env bash
# Regenerate every file in evidence/ from the archived truth-run logs and
# check it matches the committed copy. Run from the repository root:
#     bash submissions/egg-hunt-nov6/regen.sh
# Needs: examples/our_logger/target/release/print and
# target/release/competitive_net_sim (cargo build --release in each).
set -euo pipefail

HERE=submissions/egg-hunt-nov6
EVIDENCE=$HERE/evidence
SCRIPTS=$HERE/scripts
PRINT=examples/our_logger/target/release/print
SIM=target/release/competitive_net_sim
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

check() {  # check <generated> <committed>
    if cmp -s "$1" "$2"; then echo "ok   $2"; else echo "DIFF $2" >&2; exit 1; fi
}

for tool in "$PRINT" "$SIM"; do
    [[ -x $tool ]] || { echo "missing $tool: build it with cargo build --release" >&2; exit 1; }
done

"$PRINT" submissions/run1/team.log --names submissions/run1/customers.txt --detail > "$WORK/run1.print.txt"
"$PRINT" runs/submit/run2/team.log --names runs/submit/run2/customers.txt --detail > "$WORK/run2.print.txt"
check "$WORK/run1.print.txt" "$EVIDENCE/run1.print.txt"
check "$WORK/run2.print.txt" "$EVIDENCE/run2.print.txt"

python3 -I "$SCRIPTS/enumerate_layouts.py" > "$WORK/layouts.txt"
python3 -I "$SCRIPTS/sorted_by_chance.py" > "$WORK/sorted_by_chance.txt"
check "$WORK/layouts.txt" "$EVIDENCE/layouts.txt"
check "$WORK/sorted_by_chance.txt" "$EVIDENCE/sorted_by_chance.txt"

for run in 1 2; do
    python3 -I "$SCRIPTS/traffic/matrix.py" "$EVIDENCE/run$run.print.txt" > "$WORK/matrix_run$run.txt"
    check "$WORK/matrix_run$run.txt" "$EVIDENCE/matrix_run$run.txt"
done

# Vault: the same world with and without echo, at run 2's load, through run 2's logger.
python3 -I "$SCRIPTS/customer/make_vault_worlds.py" . "$WORK" > /dev/null
for world in plain echo; do
    "$SIM" run-world "$WORK/vault-$world.toml" --load-scale 1.25 \
        --program runs/submit/run2/switch.wasm --team-log "$WORK/vault-$world.team" > /dev/null
    "$PRINT" "$WORK/vault-$world.team" --names "$WORK/names.txt" --detail > "$WORK/vault-$world.print.txt"
done
{
    python3 -I "$SCRIPTS/customer/seq0_cells.py" "$EVIDENCE/run1.print.txt" Vault Netflix Cam-B
    python3 -I "$SCRIPTS/customer/seq0_cells.py" "$EVIDENCE/run2.print.txt" Vault Netflix Ledger Cam-B Steam c33 c54
    for world in plain echo; do
        python3 -I "$SCRIPTS/customer/seq0_cells.py" "$WORK/vault-$world.print.txt" Vault | sed "s|$WORK/|sim:|"
    done
} > "$WORK/seq0_cells.txt"
check "$WORK/seq0_cells.txt" "$EVIDENCE/seq0_cells.txt"

# S6->S7: worlds/lossy run16 (harness queue on S6->S7) by queue depth and
# load, through run 2's logger, against the truth runs' drops.
python3 -I "$SCRIPTS/physical/make_queue_worlds.py" . "$WORK" 10 14 18 > /dev/null
SWEEP=(q18:0.5 q18:0.75 q18:1.0 q18:1.25 q14:1.0 q14:1.25 q10:1.0 q10:1.25)
for point in "${SWEEP[@]}"; do
    world=${point%%:*} load=${point##*:}
    "$SIM" run-world "$WORK/$world.toml" --load-scale "$load" \
        --program runs/submit/run2/switch.wasm --team-log "$WORK/$world-$load.team" > /dev/null
    "$PRINT" "$WORK/$world-$load.team" --detail > "$WORK/$world-$load.print.txt"
done
python3 -I "$SCRIPTS/physical/s6s7_drops.py" \
    "truth-run1(1.0)=$EVIDENCE/run1.print.txt" "truth-run2(1.25)=$EVIDENCE/run2.print.txt" \
    $(for point in "${SWEEP[@]}"; do w=${point%%:*} l=${point##*:}; echo "sim-$w@$l=$WORK/$w-$l.print.txt"; done) \
    > "$WORK/s6s7_drops.txt"
check "$WORK/s6s7_drops.txt" "$EVIDENCE/s6s7_drops.txt"

# Early keepalive silences: worlds/truth-like/run1 with no keepalive gaps,
# through each run's logger at that run's load.
python3 -I "$SCRIPTS/physical/make_nogap_world.py" . "$WORK" > /dev/null
"$SIM" run-world "$WORK/nogap.toml" --load-scale 1.0 \
    --program submissions/run1/switch.wasm --team-log "$WORK/nogap-run1.team" > /dev/null
"$SIM" run-world "$WORK/nogap.toml" --load-scale 1.25 \
    --program runs/submit/run2/switch.wasm --team-log "$WORK/nogap-run2.team" > /dev/null
for run in 1 2; do
    "$PRINT" "$WORK/nogap-run$run.team" --detail > "$WORK/nogap-run$run.print.txt"
done
python3 -I "$SCRIPTS/physical/early_silences.py" 6000 \
    "truth-run1=$EVIDENCE/run1.print.txt" "sim-nogap-run1=$WORK/nogap-run1.print.txt" \
    "truth-run2=$EVIDENCE/run2.print.txt" "sim-nogap-run2=$WORK/nogap-run2.print.txt" \
    > "$WORK/early_silences.txt"
check "$WORK/early_silences.txt" "$EVIDENCE/early_silences.txt"
