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
        .testTarget(name: "ItemTests", dependencies: [isLinux ? "Shim" : "Crypto", "Core"]),
        .testTarget(name: "KindTests", dependencies: [isLinux ? .target(name: "Shim") : .byName(name: "Crypto"), "Core"]),
        .testTarget(name: "ListTests", dependencies: isLinux ? ["Shim"] : ["Crypto"]),
        .testTarget(name: "JoinedTests", dependencies: ["Core"] + (isLinux ? ["Shim"] : [])),
        .testTarget(name: "PlainTests", dependencies: ["Core"]),
    ]
)
