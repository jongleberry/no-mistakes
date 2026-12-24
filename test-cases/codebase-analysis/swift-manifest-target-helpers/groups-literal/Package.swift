// swift-tools-version:5.9
import Foundation
import PackageDescription

let isLinux = ProcessInfo.processInfo.environment["LINUX"] != nil

let package = Package(
    name: "Shop",
    targets: [
        .target(name: "Core"),
        .target(name: "Crypto"),
        .target(name: "Shim"),
        .testTarget(name: "AppTests", dependencies: ["Core"] + (isLinux ? ["Shim"] : ["Crypto"])),
        .testTarget(name: "CardTests", dependencies: ["Core"] + (isLinux ? ["Shim"] : ["Crypto"])),
        .testTarget(name: "DefaultTests", dependencies: ["Core"] + (isLinux ? ["Shim"] : [])),
        .testTarget(name: "SuiteTests", dependencies: ["Core"]),
    ] + (isLinux
        ? [.testTarget(name: "SuiteLinuxTests", dependencies: ["Shim"])]
        : [.testTarget(name: "SuiteAppleTests", dependencies: ["Crypto"])])
)
