// swift-tools-version:5.9
import PackageDescription

let suffix = Context.environment["EDITION"] ?? "UI"
let folder = Context.environment["THEME"] ?? "Colors"

let package = Package(
    name: "Computed",
    dependencies: [
        .package(path: "../Modules/" + folder),
        .package(path: "../Catalog"),
        .package(name: "Pay" + suffix, path: "../Payments"),
    ],
    targets: [
        .target(name: "Core"),
        .target(name: "CoreUI"),
        .target(name: "App", dependencies: [.target(name: "Core" + suffix)]),
        .testTarget(name: "AppTests", dependencies: ["App"]),
        .target(name: "Bare", dependencies: ["Core" + suffix, "Core\(suffix)", "Core".appending("UI")]),
        .testTarget(name: "BareTests", dependencies: ["Bare"]),
        .target(name: "Store", dependencies: [.product(name: "Items" + suffix, package: "catalog")]),
        .testTarget(name: "StoreTests", dependencies: ["Store"]),
        // The name is complete, so the product is found by its name.
        .target(name: "Offers", dependencies: [.product(name: "Items", package: "cat" + suffix)]),
        .testTarget(name: "OffersTests", dependencies: ["Offers"]),
        .target(name: "Checkout", dependencies: [.product(name: "Billing", package: "payments")]),
        .testTarget(name: "CheckoutTests", dependencies: ["Checkout"]),
        .target(name: "Theme", dependencies: ["Colors"]),
        .testTarget(name: "ThemeTests", dependencies: ["Theme"]),
    ]
)
