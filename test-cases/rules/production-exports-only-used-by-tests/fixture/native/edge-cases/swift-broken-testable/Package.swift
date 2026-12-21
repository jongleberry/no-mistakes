// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "BrokenTestablePkg",
    targets: [
        .target(name: "CoreLib"),
        .target(name: "BrokenConsumer", dependencies: ["CoreLib"]),
        .testTarget(name: "CoreLibTests", dependencies: ["CoreLib"]),
    ]
)
