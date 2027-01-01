#!/usr/bin/env bash
# Packs macos/build/Ferrolight.app, made by scripts/bundle-macos-app.sh, as the
# release publishes it, and fails if it has grown past its size limits.
#
#   scripts/package-macos-app.sh VERSION OUTPUT-FOLDER [APP]
#
# Writes to OUTPUT-FOLDER:
# - Ferrolight-VERSION-macOS.zip, and its checksum file, <zip>.sha256;
# - Ferrolight-VERSION-macOS-symbols.zip, the debug symbols (dSYM) that turn the
#   addresses in a crash report into names. The app itself carries none.
#
# scripts/test-package-macos-app.sh tests it.
set -euo pipefail

if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "usage: $0 VERSION OUTPUT-FOLDER [APP]" >&2
    exit 2
fi
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="$1" out="$2" app="${3:-$root/macos/build/Ferrolight.app}"

# The most the zip and the unzipped app may take, in bytes, a little over what
# they take now (docs/research/notes/app_size.md). Raise one only for something
# worth its size, and say so in the pull request.
zip_limit=6900000
app_limit=13700000

symbols="$root/macos/build/Ferrolight.app.dSYM"
for made in "$app" "$symbols"; do
    if [[ ! -d "$made" ]]; then
        echo "error: $made is missing; run scripts/bundle-macos-app.sh first" >&2
        exit 1
    fi
done

mkdir -p "$out"
zip="Ferrolight-$version-macOS.zip"
ditto -c -k --keepParent "$app" "$out/$zip"
(cd "$out" && shasum -a 256 "$zip" > "$zip.sha256")
ditto -c -k --keepParent "$symbols" "$out/${zip%.zip}-symbols.zip"

zip_size="$(stat -f %z "$out/$zip")"
app_size="$(find "$app" -type f -exec stat -f %z {} + | awk '{ total += $1 } END { print total }')"
echo "$zip: $zip_size bytes; unzipped: $app_size bytes"
if ((zip_size > zip_limit)); then
    echo "error: $zip takes $zip_size bytes, over its size limit of $zip_limit" >&2
    exit 1
fi
if ((app_size > app_limit)); then
    echo "error: the unzipped app takes $app_size bytes, over its size limit of $app_limit" >&2
    exit 1
fi
