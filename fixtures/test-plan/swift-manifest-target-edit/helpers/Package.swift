// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Helpers",
    targets: [
        .testTarget(name: "HelpersTests", swiftSettings: [.define("PROOF")]),
    ]
)
