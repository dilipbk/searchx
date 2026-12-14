// swift-tools-version:5.9
// The macOS interface of Ferrolight: an AppKit floating panel with SwiftUI contents
// over the Rust core (ADR 0003). Build the core first with
// scripts/build-core-xcframework.sh; see README.md.

import PackageDescription

let package = Package(
    name: "Ferrolight",
    // macOS 26 for Liquid Glass (ADR 0011). Written as a string: `.v26` needs
    // swift-tools-version 6.2, which would also turn on the Swift 6 language mode.
    platforms: [.macOS("26.0")],
    products: [
        .executable(name: "Ferrolight", targets: ["Ferrolight"]),
        .executable(name: "FerrolightSnapshots", targets: ["FerrolightSnapshots"]),
    ],
    targets: [
        // The Rust core's C-compatible boundary, built by scripts/build-core-xcframework.sh.
        .binaryTarget(
            name: "FerrolightCore",
            path: "Frameworks/FerrolightCore.xcframework"
        ),
        .target(
            name: "FerrolightKit",
            dependencies: ["FerrolightCore"]
        ),
        .executableTarget(
            name: "Ferrolight",
            dependencies: ["FerrolightKit"]
        ),
        .executableTarget(
            name: "FerrolightSnapshots",
            dependencies: ["FerrolightKit"]
        ),
        .testTarget(
            name: "FerrolightKitTests",
            dependencies: ["FerrolightKit"]
        ),
    ]
)
