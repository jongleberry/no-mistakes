// swift-tools-version:5.9
import PackageDescription

import Foundation

let extra = ProcessInfo.processInfo.environment["STAGING"] == nil ? [] : ["Theme"]

let package = Package(
    name: "Shop",
    products: [.library(name: "CatalogKit", targets: ["Catalog"] + extra)],
    targets: [.target(name: "Catalog"), .target(name: "Theme")]
)
