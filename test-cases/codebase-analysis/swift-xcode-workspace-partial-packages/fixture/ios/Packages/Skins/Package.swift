// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Skins",
    products: [.library(name: "Theme", targets: ["Skins"])],
    targets: [
        .target(name: "Skins"),
    ]
)
