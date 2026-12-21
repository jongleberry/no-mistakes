// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "SwiftGraphGaps",
    targets: [
        .target(name: "Core"),
        .systemLibrary(name: "CLib"),
        .binaryTarget(name: "Prebuilt", path: "Artifacts/Prebuilt.xcframework"),
        .target(name: "App", dependencies: ["Core", "CLib", "Prebuilt"]),
        .testTarget(name: "AppTests", dependencies: ["App"]),
    ]
)
