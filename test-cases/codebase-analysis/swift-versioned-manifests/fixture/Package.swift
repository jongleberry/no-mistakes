// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "VersionedDemo",
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
