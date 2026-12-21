// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "VersionedOnly",
    targets: [
        .target(name: "OnlyLib"),
        .testTarget(name: "OnlyTests", dependencies: ["OnlyLib"]),
    ]
)
