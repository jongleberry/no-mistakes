// swift-tools-version:5.9
import PackageDescription

let edition = Context.environment["EDITION"] ?? "UI"

let package = Package(
    name: "Shop",
    targets: [
        .target(name: "Core"),
        .target(name: "CoreUI"),
        .target(name: "Store", dependencies: [.target(name: "Core" + edition)]),
        .testTarget(name: "StoreTests", dependencies: ["Store"]),
    ]
)
