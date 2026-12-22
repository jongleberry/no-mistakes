// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "AppPkg",
    dependencies: [
        .package(path: "../core"),
    ],
    targets: [
        .target(
            name: "AppFeature",
            dependencies: [
                .product(name: "CoreModels", package: "core"),
                .product(name: "CoreAPI", package: "core"),
            ]
        ),
        .testTarget(
            name: "AppTests",
            dependencies: [
                "AppFeature",
                .product(name: "CoreModels", package: "core"),
                .product(name: "CoreAPI", package: "core"),
            ]
        ),
    ]
)
