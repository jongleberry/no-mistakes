// swift-tools-version: 5.9
import PackageDescription
let edition = Context.environment["EDITION"] ?? "UI"
let package = Package(
    name: "Core",
    platforms: [.iOS(.v17)],
    dependencies: [
        .package(url: "https://example.invalid/core-support.git", .upToNextMinor(from: "1.2.0")),
    ],
    targets: [
        .target(name: "Base"),
        .target(name: "Core", dependencies: [.target(name: "Base" + edition)]),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
