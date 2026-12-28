#!/usr/bin/env bash
# Writes the release notes for a Ferrolight preview to standard output, from
# release/notes-template.md.
#
#   scripts/render-release-notes.sh VERSION RELEASE-FOLDER MIN-MACOS
#
# RELEASE-FOLDER holds the release's checksum files, as the Release workflow
# assembles them: Ferrolight-VERSION-macOS.zip.sha256, and
# Ferrolight-VERSION-Windows-ARCH.zip.sha256 and .7z.sha256 for x64 and arm64,
# each one line, "<sha256>  <file>".
# The checksums in the notes are read from them, so the notes cannot disagree
# with the files published beside them. The minimum Windows build is read from
# the app's project. scripts/test-render-release-notes.sh tests it.
set -euo pipefail

if [[ $# -ne 3 ]]; then
    echo "usage: $0 VERSION RELEASE-FOLDER MIN-MACOS" >&2
    exit 2
fi
version="$1" folder="$2" min_macos="$3"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# The checksum in the checksum file of the download named $1, checked to be its own.
checksum() {
    local zip="$1" file="$folder/$1.sha256" line sum name
    if [[ ! -f "$file" ]]; then
        echo "error: $file is missing" >&2
        return 1
    fi
    line="$(head -n 1 "$file")"
    sum="${line%%  *}"
    name="${line#*  }"
    name="${name%$'\r'}"
    if [[ ! "$sum" =~ ^[0-9a-f]{64}$ ]]; then
        echo "error: $file does not start with a SHA-256 checksum" >&2
        return 1
    fi
    if [[ "$name" != "$zip" ]]; then
        echo "error: $file is for $name, not $zip" >&2
        return 1
    fi
    printf '%s' "$sum"
}

macos_zip="Ferrolight-$version-macOS.zip"
x64_zip="Ferrolight-$version-Windows-x64.zip"
arm64_zip="Ferrolight-$version-Windows-arm64.zip"
x64_7z="Ferrolight-$version-Windows-x64.7z"
arm64_7z="Ferrolight-$version-Windows-arm64.7z"
macos_sha256="$(checksum "$macos_zip")"
x64_sha256="$(checksum "$x64_zip")"
arm64_sha256="$(checksum "$arm64_zip")"
x64_7z_sha256="$(checksum "$x64_7z")"
arm64_7z_sha256="$(checksum "$arm64_7z")"

project="$root/windows/src/Ferrolight.App/Ferrolight.App.csproj"
min_windows_build="$(sed -n 's|.*<TargetPlatformMinVersion>10\.0\.\([0-9]*\)\.0</TargetPlatformMinVersion>.*|\1|p' "$project")"
if [[ ! "$min_windows_build" =~ ^[0-9]+$ ]]; then
    echo "error: the minimum Windows build could not be read from $project" >&2
    exit 1
fi

notes="$(<"$root/release/notes-template.md")"
notes="${notes//'{{VERSION}}'/$version}"
notes="${notes//'{{MACOS_ZIP}}'/$macos_zip}"
notes="${notes//'{{MACOS_SHA256}}'/$macos_sha256}"
notes="${notes//'{{MIN_MACOS}}'/$min_macos}"
notes="${notes//'{{WINDOWS_X64_ZIP}}'/$x64_zip}"
notes="${notes//'{{WINDOWS_X64_SHA256}}'/$x64_sha256}"
notes="${notes//'{{WINDOWS_ARM64_ZIP}}'/$arm64_zip}"
notes="${notes//'{{WINDOWS_ARM64_SHA256}}'/$arm64_sha256}"
notes="${notes//'{{WINDOWS_X64_7Z}}'/$x64_7z}"
notes="${notes//'{{WINDOWS_X64_7Z_SHA256}}'/$x64_7z_sha256}"
notes="${notes//'{{WINDOWS_ARM64_7Z}}'/$arm64_7z}"
notes="${notes//'{{WINDOWS_ARM64_7Z_SHA256}}'/$arm64_7z_sha256}"
notes="${notes//'{{MIN_WINDOWS_BUILD}}'/$min_windows_build}"

if [[ "$notes" == *'{{'* ]]; then
    echo "error: the template has a placeholder this script does not fill:" >&2
    grep -o '{{[A-Z0-9_]*}}' <<<"$notes" >&2
    exit 1
fi
printf '%s\n' "$notes"
