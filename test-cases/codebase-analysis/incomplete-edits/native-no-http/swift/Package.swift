// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Catalog",
    targets: [
        .target(name: "Catalog"),
        .testTarget(name: "CatalogTests", dependencies: ["Catalog"]),
        .testTarget(name: "OtherTests"),
    ]
)
