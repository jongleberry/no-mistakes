// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Shop",
    products: [.library(name: "Catalog", targets: ["Catalog"]), library("Theme")],
    targets: [.target(name: "Catalog")]
)
