#!/usr/bin/env bash
# Builds the macOS app in release for Apple silicon and Intel, assembles
# macos/build/Ferrolight.app and signs it ad hoc. Build the core first with
# scripts/build-core-xcframework.sh.
#
# Run from anywhere on a Mac with Xcode installed:
#   scripts/bundle-macos-app.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root/macos"

if [[ ! -d Frameworks/FerrolightCore.xcframework ]]; then
    echo "error: run scripts/build-core-xcframework.sh first" >&2
    exit 1
fi

binaries=()
for arch in arm64 x86_64; do
    triple="$arch-apple-macosx14.0"
    swift build -c release --product Ferrolight --triple "$triple"
    binaries+=("$(swift build -c release --triple "$triple" --show-bin-path)/Ferrolight")
done

app="build/Ferrolight.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
lipo -create "${binaries[@]}" -output "$app/Contents/MacOS/Ferrolight"

cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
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
    <string>0.0.0</string>
    <key>CFBundleVersion</key>
    <string>0.0.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>LSUIElement</key>
    <true/>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"

echo "Built $root/macos/$app ($(lipo -archs "$app/Contents/MacOS/Ferrolight"))"
