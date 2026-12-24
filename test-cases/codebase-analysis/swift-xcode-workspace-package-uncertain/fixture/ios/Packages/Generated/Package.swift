// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Generated",
    products: iconProducts(),
    targets: [
        .target(name: "IconSet"),
        .testTarget(name: "IconSetTests", dependencies: ["IconSet"]),
    ]
)
