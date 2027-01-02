// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Ink",
    targets: [.testTarget(name: "InkTests", swiftSettings: [.define("PROOF")])]
)
