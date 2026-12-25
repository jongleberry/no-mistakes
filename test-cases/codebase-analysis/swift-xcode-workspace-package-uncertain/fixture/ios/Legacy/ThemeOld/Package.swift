// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "ThemeOld",
    products: [.library(name: "Theme", targets: ["ThemeOld"])],
    targets: [
        .target(name: "ThemeOld"),
        .testTarget(name: "ThemeOldTests", dependencies: ["ThemeOld"]),
    ]
)
