// swift-tools-version: 5.9
import PackageDescription
let package = Package(name: "Print", dependencies: [
    .package(path: "../East"), .package(path: "../West")
], targets: [
    .target(name: "Morning", dependencies: [.product(name: "InkKit", package: "East")], path: "Common"),
    .target(name: "Evening", dependencies: [.product(name: "InkKit", package: "West")], path: "Common")
])
