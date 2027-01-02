// swift-tools-version: 6.0
import PackageDescription

let corePath = ["CustomLib", "Core"].joined(separator: "/")

let package = Package(
    name: "ComputedLib",
    products: [
        .library(name: "Core", targets: ["Core"]),
    ],
    targets: [
        .target(name: "Core", path: corePath),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
    ]
)
