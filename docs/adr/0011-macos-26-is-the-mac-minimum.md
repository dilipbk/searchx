# macOS 26 is the Mac minimum

The Mac interface needs macOS 26 or later, in place of macOS 14 (ADR 0003). The look in ADR 0010 is built on Liquid Glass, which only macOS 26 has, and Ferrolight keeps one look on the Mac with no fallback. 0.2.0 is the last release for macOS 14 and 15, and the notes of the release that raises the minimum say so. Windows stays at Windows 11 22H2 (10.0.22621).

## Considered Options

- **Keep macOS 14, with a second look for 14 and 15** made of `NSVisualEffectView`: two looks to build, test and screenshot, and the older one would be seen less and so checked less.
- **Raise to macOS 15:** gains nothing for the look, since Liquid Glass is a macOS 26 feature.

## Consequences

The macOS builds on GitHub Actions need a runner image with Xcode 26 and the macOS 26 SDK. The deployment target in `Package.swift`, the core's `MACOSX_DEPLOYMENT_TARGET` and the app's `LSMinimumSystemVersion` move together. People on macOS 14 or 15 keep 0.2.0, which works but gets no further updates.
