// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Shop",
    products: [
        .library(name: "Login", targets: ["Login"]),
    ],
    dependencies: [
        .package(url: "https://example.com/lottie-ios", from: "4.0.0"),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
        .target(name: "Theme", path: "Modules/Theme"),
        .target(name: "Icons"),
        .testTarget(name: "ThemeTests", dependencies: ["Theme", "Icons"]),
        .target(name: "Profile"),
        .target(name: "Login", dependencies: ["Core"]),
        .testTarget(name: "LoginTests", dependencies: ["Login"]),
        .target(name: "Cart", dependencies: ["Core", "Login"]),
        .testTarget(name: "CartTests", dependencies: ["Cart"]),
        .target(name: "CartScreen", dependencies: ["Core", "Cart", .product(name: "Lottie", package: "lottie-ios")]),
        .testTarget(name: "CartScreenTests", dependencies: ["CartScreen"]),
        .testTarget(name: "ProfileTests", dependencies: ["Profile"], path: "Checks/Profile"),
    ]
)
