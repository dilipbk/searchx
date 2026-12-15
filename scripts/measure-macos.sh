#!/usr/bin/env bash
# Measures Ferrolight's speed, memory and idle numbers on this Mac and writes
# them, beside their targets, as a Markdown table to paste into
# docs/PERFORMANCE.md. See that page for what each number means.
#
# Run from anywhere on a Mac with Xcode and rustup installed:
#   scripts/measure-macos.sh
#
# It builds the core and the app in release mode, runs the search core's speed
# gate and crawl measurement, writes a tree of 500,000 empty files in a new
# folder under the temporary folder, and runs the app with --measure over it:
# the app indexes the tree (never your home folder), shows its panel 60 times,
# half of them with the Preview on, and types a Query into it each time, types for 20 s more while macOS's
# sample tool records where the app's time goes, then sits hidden for two
# readings of three minutes. It takes about 15 minutes; leave the Mac alone
# meanwhile. It keeps the Mac awake, and if the app hangs it records where in a
# ferrolight-hang file beside the report. It needs no permission, makes no
# network request beyond what building needs, and removes everything it wrote
# except the report and the profile of the typing beside it.
#
# Options:
#   --quick        a check that it works: 20,000 files, 10 runs, 20 s idle
#                  readings, 8 s profiled, no crawl measurement. Not for
#                  publishing.
#   --no-build     use the core and app already built
#   --no-core      skip the search core's speed gate and crawl measurement
#   --files N      files in the tree (default 500,000)
#   --runs N       times the panel is shown with the Preview off, and
#                  again with it on (default 30)
#   --idle S       seconds of each idle reading (default 180)
#   --output DIR   where the report goes (default macos/build/performance)
set -euo pipefail

if [[ "$(uname -s)" != Darwin ]]; then
    echo "error: this measures the macOS app; run it on a Mac" >&2
    exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

files=500000
runs=30
idle=180
profile_seconds=20
mode=full
build=1
core=1
crawl=1
output="$root/macos/build/performance"

while (($#)); do
    case "$1" in
        --quick) files=20000 runs=10 idle=20 profile_seconds=8 crawl=0 mode=quick ;;
        --no-build) build=0 ;;
        --no-core) core=0 ;;
        --files) files="$2"; shift ;;
        --runs) runs="$2"; shift ;;
        --idle) idle="$2"; shift ;;
        --output) output="$2"; shift ;;
        *) echo "error: unknown option $1 (see the top of $0)" >&2; exit 2 ;;
    esac
    shift
done

# Everything is written in one new folder, removed however the script ends.
# The .noindex folder keeps Spotlight from reading the tree meanwhile.
scratch="$(mktemp -d "${TMPDIR:-/tmp}/ferrolight-measure.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT
trap 'exit 130' INT TERM
# Keep the display and the Mac awake until the script ends: a sleeping display
# never refreshes, which slows every timed key to a second, and a sleeping Mac
# stops the run altogether.
caffeinate -dims -w $$ &
workspace="$scratch/measure.noindex"
inputs="$scratch/inputs"
mkdir -p "$workspace" "$inputs" "$output"

if ((build)); then
    scripts/build-core-xcframework.sh
    scripts/bundle-macos-app.sh
fi
binary="$root/macos/build/Ferrolight.app/Contents/MacOS/Ferrolight"
if [[ ! -x "$binary" ]]; then
    echo "error: $binary is missing; run without --no-build" >&2
    exit 1
fi

# The Mac, by model, chip, memory and macOS version only: never its serial
# number, its name or the user's.
hardware="$(system_profiler SPHardwareDataType 2>/dev/null || true)"
field() {
    printf '%s\n' "$hardware" | sed -n "s/^ *$1: *//p" | head -n 1
}
model_name="$(field 'Model Name')"
model_id="$(field 'Model Identifier')"
chip="$(field 'Chip')"
[[ -n "$chip" ]] || chip="$(field 'Processor Name')"
memory="$(field 'Memory')"
[[ -n "$model_id" ]] || model_id="$(sysctl -n hw.model)"
[[ -n "$chip" ]] || chip="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true)"
[[ -n "$memory" ]] || memory="$(($(sysctl -n hw.memsize) / 1073741824)) GB"
commit="$(git rev-parse --short=12 HEAD 2>/dev/null || echo unknown)"
dirty=false
if [[ -n "$(git status --porcelain --untracked-files=no 2>/dev/null)" ]]; then
    dirty=true
fi
{
    echo "measure: machine.model_name=${model_name:-Mac}"
    echo "measure: machine.model_id=$model_id"
    echo "measure: machine.chip=$chip"
    echo "measure: machine.memory=$memory"
    echo "measure: machine.macos=$(sw_vers -productVersion) ($(sw_vers -buildVersion))"
    echo "measure: run.commit=$commit"
    echo "measure: run.dirty=$dirty"
    echo "measure: run.date=$(date +%Y-%m-%d)"
    echo "measure: run.mode=$mode"
} > "$inputs/machine.txt"
cat "$inputs/machine.txt"
includes=(--include "$inputs/machine.txt")

# The search core, measured by its own tests. A missed target is reported, not
# fatal: the tests print their numbers before they check them.
if ((core)); then
    echo "== Search core speed gate"
    cargo test --release -p ferrolight-core --test speed_gate -- --ignored --nocapture \
        > "$inputs/speed_gate.txt" 2>&1 || echo "note: the speed gate failed; see the report"
    grep '^measure: ' "$inputs/speed_gate.txt" || true
    includes+=(--include "$inputs/speed_gate.txt")
    if ((crawl)); then
        echo "== Crawl measurement"
        cargo test --release -p ferrolight-core --test crawl -- --ignored --nocapture \
            > "$inputs/crawl.txt" 2>&1 || echo "note: the crawl measurement failed; see the report"
        grep '^measure: ' "$inputs/crawl.txt" || true
        includes+=(--include "$inputs/crawl.txt")
    fi
fi

# The tree is written by a process of its own, so that writing it leaves
# nothing in the measured app's memory.
echo "== Writing $files files"
"$binary" --measure --write-tree --workspace "$workspace" --files "$files"

stamp="$(date +%Y-%m-%d-%H%M%S)"
report="$output/ferrolight-performance-$stamp.md"
profile="$output/ferrolight-keystroke-profile-$stamp.txt"
echo "== Measuring the app (about $(((idle * 2 + runs * 4 + profile_seconds + 60) / 60)) minutes; leave the Mac alone)"
# Far longer than a run takes even with the display asleep; past it the app is
# taken to be stuck, and where it was stuck is written beside the report.
limit=$((idle * 2 + runs * 30 + profile_seconds + 420))
scripts/run-with-watchdog.sh "$limit" "$output/ferrolight-hang-$stamp.txt" \
    "$binary" --measure --workspace "$workspace" --files "$files" --runs "$runs" --idle "$idle" \
    "${includes[@]}" --report "$report" --profile "$profile" --profile-seconds "$profile_seconds"

echo
echo "Wrote $report"
if [[ -f "$profile" ]]; then
    echo "Wrote $profile: where the app's time went while typing. Send it with the report."
fi
