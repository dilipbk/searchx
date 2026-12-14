#!/usr/bin/env bash
# Builds the Ferrolight core's C-compatible boundary for Apple silicon and Intel
# Macs and wraps it, with its header, as macos/Frameworks/FerrolightCore.xcframework.
#
# Run from anywhere on a Mac with Xcode and rustup installed:
#   scripts/build-core-xcframework.sh
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

targets=(aarch64-apple-darwin x86_64-apple-darwin)
# The macOS app supports macOS 26 and later (ADR 0011); build the core for the same.
export MACOSX_DEPLOYMENT_TARGET=26.0

# Install the toolchain rust-toolchain.toml pins, with the components it lists,
# instead of leaving rustup to install it on first use, which rustup warns it
# will stop doing.
channel="$(sed -n 's/^channel *= *"\([^"]*\)".*$/\1/p' rust-toolchain.toml)"
if [[ -z "$channel" ]]; then
    echo "error: rust-toolchain.toml names no channel" >&2
    exit 1
fi
component_args=()
for component in $(sed -n 's/^components *= *\[\(.*\)\].*$/\1/p' rust-toolchain.toml | tr -d '" ' | tr ',' ' '); do
    component_args+=(--component "$component")
done
rustup toolchain install "$channel" --profile minimal --no-self-update ${component_args[@]+"${component_args[@]}"}
rustup target add --toolchain "$channel" "${targets[@]}"
rustup show active-toolchain

libs=()
for target in "${targets[@]}"; do
    cargo build --release --locked -p ferrolight-ffi --target "$target"
    libs+=("target/$target/release/libferrolight_ffi.a")
done

work="target/xcframework"
rm -rf "$work"
mkdir -p "$work"
lipo -create "${libs[@]}" -output "$work/libferrolight_ffi.a"
lipo -info "$work/libferrolight_ffi.a"

output="macos/Frameworks/FerrolightCore.xcframework"
rm -rf "$output"
mkdir -p "$(dirname "$output")"
xcodebuild -create-xcframework \
    -library "$work/libferrolight_ffi.a" \
    -headers crates/ferrolight-ffi/include \
    -output "$output"

echo "Built $output"
