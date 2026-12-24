// swift-tools-version:5.9
import PackageDescription

enum Names {
    static let catalog = "Catalog"
}

let package = Package(
    name: "Shop",
    products: [.library(name: "CatalogKit", targets: [Names.catalog])],
    targets: [.target(name: "Catalog"), .target(name: "Theme")]
)
