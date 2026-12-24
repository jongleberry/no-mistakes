// swift-tools-version:5.9
import PackageDescription

let core = "Core"
let profile = "Profile"

/// A feature module and its tests.
func feature(_ name: String, uses dependencies: [Target.Dependency] = []) -> [Target] {
    // The test target has the name of the module.
    let tests = "\(name)Tests"
    return [
        .target(name: name, dependencies: [.target(name: core)] + dependencies),
        .testTarget(name: tests, dependencies: [.target(name: name)]),
    ]
}

private func library(name: String, path: String? = nil) -> Target {
    .target(name: name, path: path)
}

func tests(for name: String, in folder: String = "Tests") -> Array<Target> {
    return [Target.testTarget(name: name + "Tests", dependencies: [.byName(name: name)], path: "\(folder)/\(name)")]
}

func screens(_ name: String) -> [PackageDescription.Target] {
    feature("\(name)Screen", uses: [.target(name: name), .product(name: "Lottie", package: "lottie-ios")])
}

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
        library(name: "Theme", path: "Modules/Theme"),
        library(name: "Icons"),
        .testTarget(name: "ThemeTests", dependencies: ["Theme", "Icons"]),
        library(name: profile),
    ] + feature("Login") + feature(
        "Cart",
        uses: ["Login"]
    ) + screens("Cart")
)

package.targets.append(contentsOf: tests(for: profile, in: "Checks"))
