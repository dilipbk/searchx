# A native interface per operating system over one shared Rust core

Ferrolight has a separate, native interface on each operating system (macOS first, then Windows, Linux later), all driving one Rust core that holds the index, ranking, memory and answers. We chose this because the interface is the thin part of the product and the part where each operating system differs most, so a native one gives the best feel and the most direct access to the floating window, hotkey, clipboard and preview, while everything expensive to get right is written once in Rust.

## Per operating system

- **macOS:** Swift, with an AppKit floating panel and SwiftUI for its contents. Supports macOS 26 and later, on Apple silicon and Intel (ADR 0011; macOS 14 and later up to 0.2.0).
- **Windows:** WinUI 3 with C#, compiled ahead of time, as Microsoft's own Command Palette and Run dialog are.
- **Linux:** decided when Linux work starts.

## Considered Options

- **Tauri 2** (one web interface in the system webview): rejected by the project owner. It was the easiest for the agent to test, and brings file preview nearly for free, at the cost of memory and a non-native feel.
- **GPUI** (one Rust interface for all three): a feasibility check on 2026-12-02 showed it builds and can be screenshot-tested without a display. We passed on it because there is still no current official release (the working route is weekly third-party snapshots), and it has no global hotkey, tray icon or per-window hide and show, so the native code would be needed anyway.

## Consequences

- The interface is written more than once, in more than one language. Anything put in an interface instead of the core has to be rebuilt for every operating system, so the core's boundary must stay strict.
- The agent building Ferrolight works on Linux and cannot run the macOS or Windows interface. Those are verified by automated builds, tests and rendered screenshots on GitHub Actions, and by the project owner on real machines.
