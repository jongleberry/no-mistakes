// swift-tools-version: 5.10
import PackageDescription

let package = Package(
    name: "Cart",
    targets: [
        .target(name: "Cart"),
        .testTarget(name: "CartChecks", dependencies: ["Cart"], path: "Checks"),
    ]
)
