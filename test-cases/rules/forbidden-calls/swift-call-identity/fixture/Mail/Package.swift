// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Mail",
    targets: [
        .target(name: "Delivery"),
        .target(name: "Desk", dependencies: ["Delivery"]),
    ]
)
