// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "App",
    dependencies: [.package(path: "../Support")],
    targets: [
        .testTarget(name: "AppTests", dependencies: [.product(name: "Harness", package: "Support")])
    ]
)
