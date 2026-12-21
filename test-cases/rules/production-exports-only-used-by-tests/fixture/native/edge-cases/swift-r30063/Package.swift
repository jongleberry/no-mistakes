// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "R30063Kit",
    targets: [
        .target(name: "Lib"),
        .testTarget(name: "LibTests", dependencies: ["Lib"]),
    ]
)
