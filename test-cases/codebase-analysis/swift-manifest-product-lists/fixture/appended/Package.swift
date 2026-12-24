// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Shop",
    products: [.library(name: "Catalog", targets: ["Catalog"])],
    targets: [.target(name: "Catalog")]
)

package.products.append(.library(name: "Theme", targets: ["Catalog"]))
