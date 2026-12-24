// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "ServerApi",
    products: [.library(name: "ServerApi", targets: ["ServerApi"])],
    targets: [.target(name: "ServerApi")]
)
