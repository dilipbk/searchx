// swift-tools-version:5.9
// The macOS interface of Ferrolight: an AppKit floating panel with SwiftUI contents
// over the Rust core (ADR 0003). Build the core first with
// scripts/build-core-xcframework.sh; see README.md.

import PackageDescription

let package = Package(
    name: "Ferrolight",
    platforms: [.macOS(.v14)],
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
