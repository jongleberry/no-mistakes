// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "App",
    targets: [
        .target(name: "App"),
        .target(name: "Orbit"),
        .testTarget(name: "AppTests", dependencies: ["App"]),
    ]
)
