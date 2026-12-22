// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "AcmeKit",
    products: [
        .library(name: "AcmeKit", targets: ["AcmeKit"]),
    ],
    targets: [
        .target(name: "AcmeKit"),
    ]
)
