// swift-tools-version: 5.9
import PackageDescription

let package = Package(
  name: "Orders",
  targets: [
    .testTarget(name: "unit", path: "Tests")
  ]
)
