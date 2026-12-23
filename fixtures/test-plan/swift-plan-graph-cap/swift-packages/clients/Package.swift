// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "ClientsPkg",
    targets: [
        .target(name: "Clients"),
        .target(name: "Models"),
        .testTarget(name: "ClientsTests", dependencies: ["Clients", "Models"]),
    ]
)
