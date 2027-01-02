// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "UI",
    products: [.library(name: "PublicUI", targets: ["Widgets", "Models"])],
    targets: [
        .target(name: "InternalUI", path: "Shared"),
        .target(name: "Widgets", path: "Shared"),
        .target(name: "Models", path: "Single")
    ]
)
