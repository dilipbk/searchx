#!/usr/bin/env bash
# Builds the macOS app in release for Apple silicon and Intel, assembles
# macos/build/Ferrolight.app and signs it ad hoc, with its debug symbols beside it
# as macos/build/Ferrolight.app.dSYM. Build the core first with
# scripts/build-core-xcframework.sh.
#
# Run from anywhere on a Mac with Xcode installed:
#   scripts/bundle-macos-app.sh
#
# The app's version (CFBundleShortVersionString and CFBundleVersion) is
# FERROLIGHT_VERSION, three numbers such as 0.1.0. The release workflow sets it
# from the tag; a local build without it is 0.0.0, older than every release,
# the same as the workspace version in Cargo.toml that the core reports to a
# build run with `swift run`. The tag is the only source of a release's version.
set -euo pipefail

version="${FERROLIGHT_VERSION:-0.0.0}"
if [[ ! "$version" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]; then
    echo "error: FERROLIGHT_VERSION must be three numbers such as 0.1.0, not '$version'" >&2
    exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root/macos"

if [[ ! -d Frameworks/FerrolightCore.xcframework ]]; then
    echo "error: run scripts/build-core-xcframework.sh first" >&2
    exit 1
fi

app="build/Ferrolight.app"
rm -rf "${app:?}" "${app:?}.dSYM"

# Build each architecture in its own scratch folder and copy its binary out at once:
# newer SwiftPM build systems put every triple's release build in the same folder,
# so a later build would otherwise overwrite the earlier one.
slices="build/slices"
rm -rf "$slices"
binaries=()
for arch in arm64 x86_64; do
    triple="$arch-apple-macosx26.0"
    scratch=".build/release-$arch"
    # An app needs no exported symbols: nothing links against it.
    swift build -c release --product Ferrolight --triple "$triple" --scratch-path "$scratch" \
        -Xlinker -no_exported_symbols
    built="$(swift build -c release --triple "$triple" --scratch-path "$scratch" --show-bin-path)/Ferrolight"
    mkdir -p "$slices/$arch"
    cp "$built" "$slices/$arch/Ferrolight"
    archs="$(lipo -archs "$slices/$arch/Ferrolight")"
    if [[ "$archs" != "$arch" ]]; then
        echo "error: the $arch build produced a binary for '$archs'" >&2
        exit 1
    fi
    binaries+=("$slices/$arch/Ferrolight")
done

mkdir -p "$app/Contents/MacOS"
lipo -create "${binaries[@]}" -output "$app/Contents/MacOS/Ferrolight"
rm -rf "$slices"

# The symbols only help to read a crash, and take a quarter of the binary: kept
# apart, then left out of the app. Before signing, as stripping undoes a signature.
dsymutil "$app/Contents/MacOS/Ferrolight" -o "$app.dSYM"
strip -rSTx "$app/Contents/MacOS/Ferrolight"

# The app icon: brand/icon/Ferrolight.icon, the Icon Composer document with its
# light, dark and tinted appearances, compiled by actool into the asset catalogue
# macOS 26 reads (Assets.car), with Ferrolight.icns beside it for older readers.
mkdir -p "$app/Contents/Resources"
xcrun actool "$root/brand/icon/Ferrolight.icon" --compile "$app/Contents/Resources" \
    --platform macosx --target-device mac --minimum-deployment-target 26.0 \
    --app-icon Ferrolight --optimization space --output-partial-info-plist "build/icon-info.plist" \
    --output-format human-readable-text --notices --warnings --errors
for compiled in Assets.car Ferrolight.icns; do
    if [[ ! -s "$app/Contents/Resources/$compiled" ]]; then
        echo "error: actool did not make $compiled from brand/icon/Ferrolight.icon" >&2
        exit 1
    fi
done

# The ...UsageDescription sentences are what macOS shows when it asks whether
# Ferrolight may list a protected folder while indexing the home folder, and,
# for NSAppleEventsUsageDescription, whether it may control Finder or System
# Events, the first time a Command asks one of them to act.
#
# NSAutoFillRequiresTextContentTypeForOneTimeCodeOnMac: no field here takes a
# one-time code. Without it macOS makes a window to offer one beside the search
# field while the Query is typed, which holds up the frame being drawn (#180).
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>Ferrolight</string>
    <key>CFBundleIconFile</key>
    <string>Ferrolight</string>
    <key>CFBundleIconName</key>
    <string>Ferrolight</string>
    <key>CFBundleIdentifier</key>
    <string>io.github.dilipbk.ferrolight</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Ferrolight</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSMinimumSystemVersion</key>
    <string>26.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSAutoFillRequiresTextContentTypeForOneTimeCodeOnMac</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSDesktopFolderUsageDescription</key>
    <string>Ferrolight lists the names of the files in your Desktop folder so you can find them, never reads what is in them, and sends nothing anywhere.</string>
    <key>NSDocumentsFolderUsageDescription</key>
    <string>Ferrolight lists the names of the files in your Documents folder so you can find them, never reads what is in them, and sends nothing anywhere.</string>
    <key>NSDownloadsFolderUsageDescription</key>
    <string>Ferrolight lists the names of the files in your Downloads folder so you can find them, never reads what is in them, and sends nothing anywhere.</string>
    <key>NSRemovableVolumesUsageDescription</key>
    <string>Ferrolight lists the names of the files on removable drives so you can find them, never reads what is in them, and sends nothing anywhere.</string>
    <key>NSNetworkVolumesUsageDescription</key>
    <string>Ferrolight lists the names of the files on network drives so you can find them, never reads what is in them, and sends nothing anywhere.</string>
    <key>NSAppleEventsUsageDescription</key>
    <string>Ferrolight asks Finder to empty the Trash, or System Events to switch dark mode, only when you choose that Command.</string>
</dict>
</plist>
PLIST
plutil -replace CFBundleShortVersionString -string "$version" "$app/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"

echo "Built $root/macos/$app $version ($(lipo -archs "$app/Contents/MacOS/Ferrolight"))"
