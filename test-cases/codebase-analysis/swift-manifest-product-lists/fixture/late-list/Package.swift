// swift-tools-version:5.9
import Foundation
import PackageDescription

let extra = ProcessInfo.processInfo.environment["CI"] != nil ? [] : ["Theme"]

let package = Package(
    name: "Shop",
    products: [.library(name: "CatalogKit", targets: extra + ["Catalog"])],
    targets: [.target(name: "Catalog"), .target(name: "Theme")]
)
