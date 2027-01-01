// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "RootWorkspace",
    products: [
        .library(name: "Core", targets: ["Core"]),
    ],
    targets: [
        .target(
            name: "Core",
            exclude: ["Fixtures"]
        ),
        .testTarget(
            name: "CoreTests",
            dependencies: ["Core"],
            exclude: ["Excluded"]
        ),
    ]
)
