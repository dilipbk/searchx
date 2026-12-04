#!/usr/bin/env bash
# Writes the release notes for a Ferrolight preview to standard output, from
# macos/release/notes-template.md.
#
#   scripts/render-release-notes.sh VERSION ZIP-NAME SHA256 MIN-MACOS
#
# The release workflow runs it with the values of the build it publishes.
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "usage: $0 VERSION ZIP-NAME SHA256 MIN-MACOS" >&2
    exit 2
fi
version="$1" zip="$2" sha256="$3" min_macos="$4"

if [[ ! "$sha256" =~ ^[0-9a-f]{64}$ ]]; then
    echo "error: '$sha256' is not a SHA-256 checksum" >&2
    exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
notes="$(<"$root/macos/release/notes-template.md")"
notes="${notes//'{{VERSION}}'/$version}"
notes="${notes//'{{ZIP}}'/$zip}"
notes="${notes//'{{SHA256}}'/$sha256}"
notes="${notes//'{{MIN_MACOS}}'/$min_macos}"

if [[ "$notes" == *'{{'* ]]; then
    echo "error: the template has a placeholder this script does not fill:" >&2
    grep -o '{{[A-Z_]*}}' <<<"$notes" >&2
    exit 1
fi
printf '%s\n' "$notes"
