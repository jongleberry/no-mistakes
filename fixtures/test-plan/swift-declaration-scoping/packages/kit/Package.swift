// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "KitPkg",
    targets: [
        .target(name: "Kit"),
        .target(name: "Consumer", dependencies: ["Kit"]),
        .testTarget(name: "KitTests", dependencies: ["Kit"])
    ]
)
