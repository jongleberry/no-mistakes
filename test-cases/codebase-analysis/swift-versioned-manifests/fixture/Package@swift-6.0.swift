// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "VersionedDemo",
    dependencies: [
        .package(path: "LocalHelper"),
    ],
    targets: [
        .target(name: "Core"),
        .target(
            name: "V6Feature",
            dependencies: [
                "Core",
                .product(name: "HelperLib", package: "LocalHelper"),
            ]
        ),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
        .testTarget(name: "V6FeatureTests", dependencies: ["V6Feature"]),
    ]
)
