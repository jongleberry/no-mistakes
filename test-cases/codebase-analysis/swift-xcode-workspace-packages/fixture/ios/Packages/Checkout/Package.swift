// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Checkout",
    products: [.library(name: "Checkout", targets: ["Checkout"])],
    dependencies: [.package(path: "../Money")],
    targets: [
        .target(name: "Checkout", dependencies: [.product(name: "Money", package: "Money")]),
        .testTarget(name: "CheckoutTests", dependencies: ["Checkout"]),
    ]
)
