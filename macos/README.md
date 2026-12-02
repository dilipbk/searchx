# Ferrolight for macOS

The macOS interface: an AppKit floating panel with SwiftUI contents over the Rust
core (ADR 0003). It needs macOS 14 or later, Xcode and rustup.

## Building the macOS app

From the repository root:

```sh
# Build the core for Apple silicon and Intel as macos/Frameworks/FerrolightCore.xcframework.
scripts/build-core-xcframework.sh

cd macos
swift build
swift test
swift run Ferrolight --self-check

# Render each screen state, light and dark, to PNG files.
swift run FerrolightSnapshots /tmp/ferrolight-screens

# Assemble macos/build/Ferrolight.app (arm64 and x86_64), signed ad hoc.
cd ..
scripts/bundle-macos-app.sh
open macos/build/Ferrolight.app
```

Run `scripts/build-core-xcframework.sh` again after any change to the Rust code.
The app has no hotkey yet: it shows its window on launch, and Esc quits it.
