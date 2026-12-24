// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Catalog",
    products: [
        .library(name: "Items", targets: ["Items"]),
        .library(name: "ItemsUI", targets: ["ItemsUI"]),
    ],
    targets: [
        .target(name: "Items"),
        .target(name: "ItemsUI"),
    ]
)
