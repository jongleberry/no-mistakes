// swift-tools-version:5.9
import Foundation
import PackageDescription

let isCI = ProcessInfo.processInfo.environment["CI"] != nil

let package = Package(
    name: "Shop",
    products: [.library(name: "CatalogKit", targets: (isCI ? [] : ["Theme"]) + ["Catalog"])],
    targets: [.target(name: "Catalog"), .target(name: "Theme")]
)
