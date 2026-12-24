// swift-tools-version:5.9
import Foundation
import PackageDescription

let extra = ProcessInfo.processInfo.environment["STAGING"] == nil ? [] : ["FeedModels"]

let package = Package(
    name: "Feeds",
    products: [.library(name: "FeedKit", targets: ["Feeds"] + extra)],
    targets: [
        .target(name: "Feeds"),
        .target(name: "FeedModels"),
    ]
)
