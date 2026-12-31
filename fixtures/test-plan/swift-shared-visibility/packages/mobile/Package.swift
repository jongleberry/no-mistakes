// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Mobile",
    dependencies: [.package(path: "../ui")],
    targets: [
        .target(name: "Basic", path: "Shared"),
        .target(name: "Extended", dependencies: [.product(name: "PublicUI", package: "ui")], path: "Shared"),
        .target(name: "Single", dependencies: [.product(name: "PublicUI", package: "ui")], path: "Single")
    ]
)
