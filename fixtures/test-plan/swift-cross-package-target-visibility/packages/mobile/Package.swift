// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "MobileApp",
    dependencies: [
        .package(path: "../ui")
    ],
    targets: [
        .target(name: "Mobile", dependencies: [.product(name: "Strings", package: "ui")]),
        .testTarget(name: "MobileTests", dependencies: ["Mobile", .product(name: "Strings", package: "ui")])
    ]
)
