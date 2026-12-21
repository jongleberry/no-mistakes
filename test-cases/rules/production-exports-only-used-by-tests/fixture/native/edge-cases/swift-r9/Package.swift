// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "R9Kit",
    products: [
        .library(name: "R9Kit", targets: ["Lib", "Other"]),
    ],
    targets: [
        .target(name: "Core"),
        .target(name: "Lib", dependencies: ["Core"]),
        .target(name: "Other"),
        .testTarget(name: "R9Tests", dependencies: ["Lib", "Other"]),
    ]
)
