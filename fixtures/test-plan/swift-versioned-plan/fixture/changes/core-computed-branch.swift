// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "Core",
    dependencies: [
        .package(url: "https://example.invalid/core-support.git", .branch(Context.environment["BRANCH"]!)),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
