// swift-tools-version:5.9
import PackageDescription

enum Names {
    static let theme = "Theme"
}

let package = Package(
    name: "Shop",
    products: [.library(name: "Catalog", targets: ["Catalog"]), .library(name: Names.theme, targets: ["Catalog"])],
    targets: [.target(name: "Catalog")]
)
