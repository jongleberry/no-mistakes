// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "PlainPkg",
    targets: [
        .target(name: "PlainLib"),
        .testTarget(name: "PlainTests", dependencies: ["PlainLib"]),
    ]
)
