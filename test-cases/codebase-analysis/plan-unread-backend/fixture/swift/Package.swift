// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "ShopClient",
    targets: [
        .target(name: "ShopClient"),
        .testTarget(name: "ShopClientTests", dependencies: ["ShopClient"]),
        .target(name: "Latin1Client"),
        .testTarget(name: "Latin1ClientTests", dependencies: ["Latin1Client"]),
    ]
)
