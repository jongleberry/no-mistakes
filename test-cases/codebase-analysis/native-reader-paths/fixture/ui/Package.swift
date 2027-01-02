// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "UI",
    targets: [
        .target(name: "UI"),
        .testTarget(name: "UITests", dependencies: ["UI"]),
    ]
)
