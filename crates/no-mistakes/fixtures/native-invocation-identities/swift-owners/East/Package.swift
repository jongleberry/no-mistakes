// swift-tools-version: 5.9
import PackageDescription
let package = Package(name: "East", products: [
    .library(name: "InkKit", targets: ["InkKit"])
], targets: [.target(name: "InkKit")])
