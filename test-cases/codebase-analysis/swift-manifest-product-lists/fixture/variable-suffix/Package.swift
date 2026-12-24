// swift-tools-version:5.9
import PackageDescription

import Foundation

let suffix = ProcessInfo.processInfo.environment["EDITION"] ?? "Pro"

let package = Package(
    name: "Shop",
    products: [.library(name: "Catalog" + suffix, targets: ["Catalog"])],
    targets: [.target(name: "Catalog"), .target(name: "Theme")]
)
