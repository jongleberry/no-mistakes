// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "SharedUI",
    products: [
        .library(name: "Strings", targets: ["Strings"]),
        .library(name: "Screens", targets: ["Screens"])
    ],
    targets: [
        .target(name: "CoreTypes"),
        .target(name: "Strings", dependencies: ["CoreTypes"]),
        .target(name: "Screens", dependencies: ["Strings"]),
        .testTarget(name: "UITests", dependencies: ["Strings", "Screens"])
    ]
)
