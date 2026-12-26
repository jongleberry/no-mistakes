// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "Core",
    dependencies: [
        .package(url: "https://example.invalid/core-support.git", .exact(Version(1, 0, 0, prereleaseIdentifiers: ["beta", "2"]))),
        .package(path: "a\\b"),
        .package(id: "scope.name", from: "1.0.0"),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
