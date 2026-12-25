// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "Core",
    dependencies: [
        .package(url: "https://example.invalid/core-support.git", .upToNextMinor(from: "1.3.0")),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: [
            // The module under test.
            "Core", // Keep this first.
        ]),
    ]
)
