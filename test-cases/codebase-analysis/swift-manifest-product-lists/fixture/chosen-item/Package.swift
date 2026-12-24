// swift-tools-version:5.9
import PackageDescription

let isLinux = false

let package = Package(
    name: "Shop",
    products: [.library(name: "CatalogKit", targets: [isLinux ? "Shim" : "Theme", "Catalog"])],
    targets: [.target(name: "Catalog"), .target(name: "Shim"), .target(name: "Theme")]
)
