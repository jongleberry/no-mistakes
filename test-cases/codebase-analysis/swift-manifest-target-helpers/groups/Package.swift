// swift-tools-version:5.9
import Foundation
import PackageDescription

let isLinux = ProcessInfo.processInfo.environment["LINUX"] != nil

// A value that is put in the place of its name stays one operand.
func app() -> Target {
    let extra: [Target.Dependency] = isLinux ? ["Shim"] : ["Crypto"]
    return .testTarget(name: "AppTests", dependencies: ["Core"] + extra)
}

func feature(_ name: String, uses extra: [Target.Dependency] = isLinux ? ["Shim"] : []) -> Target {
    .testTarget(name: "\(name)Tests", dependencies: ["Core"] + extra)
}

func suite(_ name: String) -> [Target] {
    [.testTarget(name: "\(name)Tests", dependencies: ["Core"])] + variant(name)
}

func variant(_ name: String) -> [Target] {
    isLinux ? [.testTarget(name: "\(name)LinuxTests", dependencies: ["Shim"])] : [.testTarget(name: "\(name)AppleTests", dependencies: ["Crypto"])]
}

let package = Package(
    name: "Shop",
    targets: [
        .target(name: "Core"),
        .target(name: "Crypto"),
        .target(name: "Shim"),
        app(),
        feature("Card", uses: isLinux ? ["Shim"] : ["Crypto"]),
        feature("Default"),
    ] + suite("Suite")
)
