// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "WidgetKit",
    targets: [
        .target(name: "WidgetKit"),
        .testTarget(name: "WidgetKitTests", dependencies: ["WidgetKit"])
    ]
)
