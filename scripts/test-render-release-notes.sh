#!/usr/bin/env bash
# Tests scripts/render-release-notes.sh: the notes name each zip and its checksum
# as read from the checksum files, explain what each system asks the first time,
# and nothing is published from checksum files that are missing or wrong.
#
#   scripts/test-render-release-notes.sh
#
# CI runs it on Linux, and the Release workflow runs it before writing the notes.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
render="$root/scripts/render-release-notes.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0

fail() {
    echo "FAIL  $1" >&2
    failures=$((failures + 1))
}

pass() {
    echo "ok    $1"
}

# A release folder as the Release workflow assembles it: each zip's checksum file
# beside it, written as `shasum -a 256` and the Windows packaging script write them.
release_folder() {
    local dir="$1" version="$2"
    mkdir -p "$dir"
    local name sum
    for name in macOS.zip Windows-x64.zip Windows-x64.7z Windows-arm64.zip Windows-arm64.7z; do
        printf 'Ferrolight %s %s\n' "$version" "$name" > "$dir/Ferrolight-$version-$name"
        sum="$(sha256sum "$dir/Ferrolight-$version-$name" | cut -d ' ' -f 1)"
        printf '%s  %s\n' "$sum" "Ferrolight-$version-$name" > "$dir/Ferrolight-$version-$name.sha256"
    done
}

checksum_of() {
    cut -d ' ' -f 1 "$1"
}

expect_contains() {
    local notes="$1" text="$2" what="$3"
    if [[ "$notes" == *"$text"* ]]; then pass "$what"; else fail "$what: \"$text\" is not in the notes"; fi
}

# The notes of a release with every download.
good="$work/good"
release_folder "$good" 0.2.0
if notes="$("$render" 0.2.0 "$good" 26.0)"; then
    pass "the notes are written for a release with every download"
else
    fail "the notes could not be written for a release with every download"
    notes=""
fi
[[ "$notes" != *'{{'* ]] && pass "every placeholder is filled" || fail "a placeholder is left: $(grep -o '{{[A-Z0-9_]*}}' <<<"$notes" | head -1)"
expect_contains "$notes" "Ferrolight 0.2.0" "the version is named"
for name in macOS.zip Windows-x64.zip Windows-x64.7z Windows-arm64.zip Windows-arm64.7z; do
    expect_contains "$notes" "Ferrolight-0.2.0-$name" "$name is named"
    expect_contains "$notes" "$(checksum_of "$good/Ferrolight-0.2.0-$name.sha256")" "the checksum of $name, from its checksum file, is given"
done
expect_contains "$notes" "Option+Space" "the Mac's hotkey is named"
expect_contains "$notes" "Alt+Space" "Windows' hotkey is named"
expect_contains "$notes" "Open Anyway" "macOS's first-open warning is explained"
expect_contains "$notes" "Run anyway" "SmartScreen's \"Run anyway\" is explained"
expect_contains "$notes" "Smart App Control" "Smart App Control blocking unsigned apps is said"
expect_contains "$notes" "tested on GitHub's ARM64 runners only" "ARM64 being tested in CI only is said"
expect_contains "$notes" "shasum -a 256 -c Ferrolight-0.2.0-macOS.zip.sha256" "the Mac zip can be checked with shasum"
expect_contains "$notes" "Get-FileHash" "the Windows zips can be checked with Get-FileHash"
expect_contains "$notes" "macOS 26.0 or later" "the minimum macOS is given"
expect_contains "$notes" "0.2.0 is the last release for macOS 14 and 15" "the notes say where macOS 14 and 15 stop"
min_build="$(sed -n 's|.*<TargetPlatformMinVersion>10\.0\.\([0-9]*\)\.0</TargetPlatformMinVersion>.*|\1|p' "$root/windows/src/Ferrolight.App/Ferrolight.App.csproj")"
[[ "$min_build" =~ ^[0-9]+$ ]] || fail "the app's minimum Windows build could not be read from its project"
expect_contains "$notes" "build $min_build" "the minimum Windows build is the app project's ($min_build)"

# Nothing is written when a checksum file is missing, malformed or for another zip.
missing="$work/missing"
release_folder "$missing" 0.2.0
rm "$missing/Ferrolight-0.2.0-Windows-arm64.zip.sha256"
if "$render" 0.2.0 "$missing" 26.0 > /dev/null 2> "$work/error"; then
    fail "notes were written without the ARM64 zip's checksum file"
else
    pass "without the ARM64 zip's checksum file, no notes are written ($(head -1 "$work/error"))"
fi

malformed="$work/malformed"
release_folder "$malformed" 0.2.0
printf 'not-a-checksum  Ferrolight-0.2.0-Windows-x64.zip\n' > "$malformed/Ferrolight-0.2.0-Windows-x64.zip.sha256"
if "$render" 0.2.0 "$malformed" 26.0 > /dev/null 2> "$work/error"; then
    fail "notes were written with a checksum that is not SHA-256"
else
    pass "with a checksum that is not SHA-256, no notes are written ($(head -1 "$work/error"))"
fi

other="$work/other"
release_folder "$other" 0.2.0
perl -pi -e 's/Ferrolight-0.2.0-macOS.zip/Ferrolight-0.1.0-macOS.zip/' "$other/Ferrolight-0.2.0-macOS.zip.sha256"
if "$render" 0.2.0 "$other" 26.0 > /dev/null 2> "$work/error"; then
    fail "notes were written from a checksum file naming another zip"
else
    pass "from a checksum file naming another zip, no notes are written ($(head -1 "$work/error"))"
fi

status=0
"$render" 0.2.0 "$good" > /dev/null 2>&1 || status=$?
[[ $status -eq 2 ]] && pass "missing arguments are refused with exit code 2" || fail "missing arguments gave exit code $status, not 2"

if [[ $failures -gt 0 ]]; then
    echo "$failures checks failed" >&2
    exit 1
fi
echo "All checks passed."
