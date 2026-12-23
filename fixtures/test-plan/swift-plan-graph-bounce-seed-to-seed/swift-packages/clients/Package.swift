// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "ClientsPkg",
    targets: [
        .target(name: "Clients"),
        .testTarget(name: "ClientsTests", dependencies: ["Clients"]),
    ]
)
