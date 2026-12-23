// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Shop",
    products: [
        // Used by the app.
        .library(name: "Catalog", targets: ["Catalog"]),
        .executable(name: "seed", targets: ["Catalog"]),
    ],
    targets: [.target(name: "Catalog")]
)
