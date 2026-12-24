// swift-tools-version:5.9
import PackageDescription

enum Names {
    static let core = "Core"
}

let package = Package(
    name: "Core",
    products: [.library(name: "CoreKit", targets: [Names.core])],
    targets: [
        .target(name: "Core"),
    ]
)
