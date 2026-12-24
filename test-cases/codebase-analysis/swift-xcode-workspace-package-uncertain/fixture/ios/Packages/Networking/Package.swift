// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Networking",
    products: [.library(name: "NetworkingKit", targets: ["Networking"])],
    targets: [
        .target(name: "Networking"),
        .testTarget(name: "NetworkingTests", dependencies: ["Networking"]),
    ]
)
