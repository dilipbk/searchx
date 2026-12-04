#!/usr/bin/env bash
# Runs a command and waits for it. If it is still running after LIMIT seconds,
# records where it is stuck with macOS's `sample` tool into REPORT, stops it
# and exits 124. Otherwise exits with the command's own status.
#
#   scripts/run-with-watchdog.sh LIMIT REPORT command [arguments...]
#
# Used by scripts/measure-macos.sh, so that a measurement that hangs on
# someone's Mac ends with a file saying where, instead of waiting forever.
# The home folder's path is replaced with ~ in REPORT, so it names no user.
set -euo pipefail

if (($# < 3)); then
    echo "usage: $0 LIMIT REPORT command [arguments...]" >&2
    exit 2
fi
limit="$1"
report="$2"
shift 2

"$@" &
pid=$!
# Ctrl-C reaches the command too; whatever ends this script, the command ends with it.
trap 'kill "$pid" 2>/dev/null || true' EXIT
trap 'exit 130' INT TERM

deadline=$((SECONDS + limit))
while kill -0 "$pid" 2>/dev/null; do
    if ((SECONDS >= deadline)); then
        echo "error: $(basename "$1") was still running after $limit s; it looks stuck" >&2
        if command -v sample >/dev/null 2>&1 && sample "$pid" 5 -file "$report" >/dev/null 2>&1; then
            sed "s|$HOME|~|g" "$report" > "$report.tmp" && mv "$report.tmp" "$report"
            echo "Where it was stuck is in $report; please send that file." >&2
        else
            echo "note: could not record where it was stuck (no sample tool, or it was refused)" >&2
        fi
        kill "$pid" 2>/dev/null || true
        sleep 2
        kill -9 "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
        exit 124
    fi
    sleep 1
done
status=0
wait "$pid" || status=$?
exit "$status"
