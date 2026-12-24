// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Clients",
    products: [.library(name: "Clients", targets: ["Clients"])],
    targets: [
        .target(name: "Clients"),
        .testTarget(name: "ClientsTests", dependencies: ["Clients"]),
    ]
)
