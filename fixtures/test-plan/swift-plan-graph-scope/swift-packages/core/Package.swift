// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "CorePkg",
    products: [
        .library(name: "CoreModels", targets: ["CoreModels"]),
        .library(name: "CoreAPI", targets: ["CoreAPI"]),
    ],
    targets: [
        .target(name: "CoreModels"),
        .target(name: "CoreAPI", dependencies: ["CoreModels"]),
        .testTarget(name: "CoreTests", dependencies: ["CoreModels", "CoreAPI"]),
    ]
)
