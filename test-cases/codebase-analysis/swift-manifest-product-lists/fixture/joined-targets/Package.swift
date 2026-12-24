// swift-tools-version:5.9
import PackageDescription

let kit = "Kit"

let package = Package(
    name: "Shop",
    products: [.library(name: "Catalog" + kit, targets: ["Catalog"] + ["Theme"])],
    targets: [.target(name: "Catalog"), .target(name: "Theme")]
)
