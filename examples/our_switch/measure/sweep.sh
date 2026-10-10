#!/usr/bin/env bash
# Run one switch-program build on every practice world at several loads.
#   sweep.sh BUILD_NAME WASM_PATH [LOADS...]     (default loads: 0.5 1 1.5 2 2.5)
# Writes out/<BUILD_NAME>/<world>-x<load>.{json,txt} next to this script.
# Env: SIM (simulator binary), JOBS (parallel runs, default 4).
set -u

if [ $# -lt 2 ]; then
    echo "usage: $0 BUILD_NAME WASM_PATH [LOADS...]" >&2
    exit 2
fi
build=$1; wasm=$2; shift 2
loads=("$@")
[ ${#loads[@]} -eq 0 ] && loads=(0.5 1 1.5 2 2.5)

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel) || exit 2
# The simulator lives in the main checkout's target/, shared by every worktree.
main=$(cd "$(git -C "$here" rev-parse --git-common-dir)/.." && pwd)
sim=${SIM:-$main/target/release/competitive_net_sim}
jobs=${JOBS:-4}

[ -x "$sim" ] || { echo "simulator not found: $sim (set SIM=)" >&2; exit 2; }
case $wasm in /*) ;; *) wasm=$PWD/$wasm ;; esac
[ -f "$wasm" ] || { echo "wasm not found: $wasm" >&2; exit 2; }

out=$here/out/$build
mkdir -p "$out"
echo "build $build: $wasm" > "$out/BUILD"
echo "sim: $sim" >> "$out/BUILD"

shopt -s nullglob
worlds=("$root"/worlds/practice/a2p*.toml)
[ ${#worlds[@]} -gt 0 ] || { echo "no worlds under $root/worlds/practice" >&2; exit 2; }

run_one() {   # world-path load
    local w=$1 l=$2 name base rc
    name=$(basename "$w" .toml)
    base=$OUT/$name-x$l
    rm -f "$base.json"
    # cwd = out dir, so any pid-named scratch log lands in ignored scratch space.
    (cd "$OUT" && "$SIM_BIN" run-world "$w" --program "$WASM" --score \
        --load-scale "$l" --json "$base.json") > "$base.txt" 2>&1
    rc=$?
    if [ ! -s "$base.json" ]; then
        printf '%-16s x%-4s ERROR (exit %d, see %s)\n' "$name" "$l" "$rc" "$base.txt"
    elif [ $rc -eq 0 ]; then
        printf '%-16s x%-4s PASS\n' "$name" "$l"
    else
        printf '%-16s x%-4s FAIL\n' "$name" "$l"
    fi
}
export -f run_one
export OUT=$out SIM_BIN=$sim WASM=$wasm

for w in "${worlds[@]}"; do
    for l in "${loads[@]}"; do
        printf '%s\0%s\0' "$w" "$l"
    done
done | xargs -0 -n 2 -P "$jobs" bash -c 'run_one "$1" "$2"' _ | sort -k1,1 -k2,2V

echo "results in $out"
