// swift-tools-version:5.9
import PackageDescription

let offered: [Product] = [.library(name: "Catalog", targets: ["Catalog"])]

let package = Package(
    name: "Shop",
    products: offered,
    targets: [.target(name: "Catalog")]
)
