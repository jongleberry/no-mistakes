// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Lint",
    products: [.library(name: "SwiftLint", targets: ["Lint"])],
    targets: [
        .target(name: "Lint"),
    ]
)
