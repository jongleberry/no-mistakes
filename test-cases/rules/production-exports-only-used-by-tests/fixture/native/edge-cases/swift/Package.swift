// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "EdgeKit",
    products: [
        .library(name: "EdgeKit", targets: ["CoreMain"]),
    ],
    targets: [
        .target(name: "CoreSub"),
        .target(name: "CoreMain", dependencies: ["CoreSub"]),
        .testTarget(name: "EdgeTests", dependencies: ["CoreMain"]),
    ]
)
