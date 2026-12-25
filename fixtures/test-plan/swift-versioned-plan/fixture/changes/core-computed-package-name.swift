// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "Core",
    dependencies: [
        .package(name: "Shared" + Context.environment["EDITION"]!, path: "../ui"),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
