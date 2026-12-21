// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "VersionedDemo",
    targets: [
        .target(name: "Core"),
        .target(name: "PatchFeature", dependencies: ["Core"]),
        .testTarget(name: "PatchFeatureTests", dependencies: ["PatchFeature"]),
    ]
)
