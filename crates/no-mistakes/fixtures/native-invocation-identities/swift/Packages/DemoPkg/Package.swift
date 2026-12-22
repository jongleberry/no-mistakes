// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "DemoPkg",
    targets: [
        .target(name: "SafeKit"),
        .target(name: "RiskyKit"),
        .target(name: "ReexportKit", dependencies: ["SafeKit"]),
        .target(name: "App", dependencies: ["SafeKit", "RiskyKit", "ReexportKit"]),
    ]
)
