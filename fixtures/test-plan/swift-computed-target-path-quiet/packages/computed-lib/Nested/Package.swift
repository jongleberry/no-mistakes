// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Nested",
    products: [
        .library(name: "Nested", targets: ["Nested"]),
    ],
    targets: [
        .target(name: "Nested"),
        .testTarget(name: "NestedTests", dependencies: ["Nested"]),
    ]
)
