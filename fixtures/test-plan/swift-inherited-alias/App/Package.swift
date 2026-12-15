// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "App",
    dependencies: [.package(path: "../Support")],
    targets: [
        .target(name: "Harness"),
        .testTarget(name: "AppTests", dependencies: [.target(name: "Harness"), .product(name: "Harness", package: "Support")])
    ]
)
