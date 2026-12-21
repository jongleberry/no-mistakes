// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "LocalHelper",
    products: [
        .library(name: "HelperLib", targets: ["HelperLib"]),
    ],
    targets: [
        .target(name: "HelperLib"),
    ]
)
