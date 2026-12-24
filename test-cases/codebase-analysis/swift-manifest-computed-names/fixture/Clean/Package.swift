// swift-tools-version:5.9
import PackageDescription

let suffix = "UI"
let modules = "../Modules/"
let catalog = "../Catalog"

let package = Package(
    name: "Clean",
    dependencies: [
        .package(path: modules + "Colors"),
        .package(path: catalog),
        .package(name: "Payments", path: "../Payments"),
    ],
    targets: [
        .target(name: "Core"),
        .target(name: "CoreUI"),
        .target(name: "App", dependencies: [.target(name: "Core" + suffix)]),
        .testTarget(name: "CleanAppTests", dependencies: ["App"]),
        .target(name: "Bare", dependencies: ["CoreUI"]),
        .testTarget(name: "CleanBareTests", dependencies: ["Bare"]),
        .target(name: "Store", dependencies: [.product(name: "Items\(suffix)", package: "catalog")]),
        .testTarget(name: "CleanStoreTests", dependencies: ["Store"]),
        .target(name: "Offers", dependencies: [.product(name: "Items", package: "catalog")]),
        .testTarget(name: "CleanOffersTests", dependencies: ["Offers"]),
        .target(name: "Checkout", dependencies: [.product(name: "Billing", package: "payments")]),
        .testTarget(name: "CleanCheckoutTests", dependencies: ["Checkout"]),
        .target(name: "Theme", dependencies: ["Colors"]),
        .testTarget(name: "CleanThemeTests", dependencies: ["Theme"]),
    ]
)
