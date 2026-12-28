#!/usr/bin/env bash
# Tests scripts/package-macos-app.sh on the app scripts/bundle-macos-app.sh made:
# it is packed with its checksum file and the symbols of that very build, and an
# app over a size limit is refused.
#
#   scripts/test-package-macos-app.sh
#
# CI runs it on macOS.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
package="$root/scripts/package-macos-app.sh"
app="$root/macos/build/Ferrolight.app"
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT
failures=0

pass() { echo "ok    $1"; }
fail() {
    echo "FAIL  $1" >&2
    failures=$((failures + 1))
}

if "$package" 0.2.0 "$work/release"; then pass "the app is packed within its size limits"; else fail "the app was not packed"; fi
if (cd "$work/release" && shasum -a 256 -c Ferrolight-0.2.0-macOS.zip.sha256); then pass "the checksum file matches the zip"; else fail "the checksum file does not match the zip"; fi

ditto -x -k "$work/release/Ferrolight-0.2.0-macOS.zip" "$work/app"
ditto -x -k "$work/release/Ferrolight-0.2.0-macOS-symbols.zip" "$work/symbols"
if codesign --verify --strict --deep "$work/app/Ferrolight.app"; then pass "the unzipped app's signature holds"; else fail "the unzipped app's signature does not hold"; fi

# Each build has an identifier for each architecture: a crash report is read with
# the symbols that carry the same one.
identifiers() { dwarfdump --uuid "$1" | awk '{ print $2, $3 }' | sort; }
binary="$(identifiers "$work/app/Ferrolight.app/Contents/MacOS/Ferrolight")"
symbols="$(identifiers "$work/symbols/Ferrolight.app.dSYM")"
if [[ -n "$binary" && "$binary" == "$symbols" ]]; then pass "the symbols are this build's ($(tr '\n' ' ' <<<"$binary"))"; else fail "the symbols are for \"$symbols\", the app is \"$binary\""; fi
# Counted, not `grep -q`, which would end nm early and fail the pipe.
named="$(nm -arch arm64 "$work/symbols/Ferrolight.app.dSYM/Contents/Resources/DWARF/Ferrolight" | grep -c ferrolight_core || true)"
if ((named > 0)); then pass "the symbols name $named of the core's functions"; else fail "the symbols do not name the core's functions"; fi

# The app with 3 MB more in it, from the file $2: refused for the reason $3.
refused() {
    local folder="$work/$1"
    mkdir -p "$folder"
    ditto "$app" "$folder/Ferrolight.app"
    head -c 3000000 "$2" > "$folder/Ferrolight.app/Contents/Resources/extra"
    if "$package" 0.2.0 "$folder/release" "$folder/Ferrolight.app" 2> "$work/error"; then
        fail "$1: an app over a size limit was packed"
    elif grep -q "$3" "$work/error"; then
        pass "$1: refused ($(<"$work/error"))"
    else
        fail "$1: refused for another reason: $(<"$work/error")"
    fi
}
# Random bytes take all of their size in the zip, and zeros almost none.
refused "a zip that is too large" /dev/urandom "zip takes .* over its size limit"
refused "an unzipped app that is too large" /dev/zero "the unzipped app takes .* over its size limit"

if ((failures > 0)); then
    echo "$failures checks failed" >&2
    exit 1
fi
echo "All checks passed."
