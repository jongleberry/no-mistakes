// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "ExplicitSources",
    products: [
        .library(name: "Core", targets: ["Core"]),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(
            name: "CoreTests",
            dependencies: ["Core"],
            path: "Tests/CoreTests",
            exclude: ["ManifestExcluded.swift"],
            sources: ["Included.swift", "PolicyExcluded.swift"]
        ),
        .testTarget(
            name: "CustomChecks",
            dependencies: ["Core"],
            path: "Checks",
            sources: ["SelectedCheck.swift"]
        ),
    ]
)
