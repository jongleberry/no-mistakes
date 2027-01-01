// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Paper",
    targets: [.testTarget(name: "PaperTests", swiftSettings: [.define("PROOF")])]
)
