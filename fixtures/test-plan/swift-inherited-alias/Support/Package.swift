// swift-tools-version: 5.9
import PackageDescription
let package = Package(
    name: "Support",
    products: [.library(name: "Harness", targets: ["Bases"])],
    targets: [.target(name: "Bases")]
)
