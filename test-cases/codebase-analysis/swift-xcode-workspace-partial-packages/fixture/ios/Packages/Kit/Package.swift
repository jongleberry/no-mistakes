// swift-tools-version:5.9
import Foundation
import PackageDescription

let suffix = ProcessInfo.processInfo.environment["EDITION"] ?? "Pro"

let package = Package(
    name: "Kit",
    products: [.library(name: "Kit" + suffix, targets: ["Kit"])],
    targets: [
        .target(name: "Kit"),
    ]
)
