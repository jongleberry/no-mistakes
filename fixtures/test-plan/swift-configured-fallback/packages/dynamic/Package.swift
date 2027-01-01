// swift-tools-version: 6.0
import PackageDescription

let dynamicTestsPath = "Extra/Tests/DynamicTests"

let package = Package(
    name: "Dynamic",
    targets: [
        .testTarget(name: "DynamicTests", path: dynamicTestsPath),
    ]
)
