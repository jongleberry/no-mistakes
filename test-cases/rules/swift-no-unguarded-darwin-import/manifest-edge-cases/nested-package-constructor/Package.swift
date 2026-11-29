// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: Package(name: "Nested").name,
    targets: [.target(name: "Lib", path: ".")]
)
