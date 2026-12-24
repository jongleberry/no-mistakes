// swift-tools-version:5.9
import Foundation
import PackageDescription

let core = "Core"
let edition = ProcessInfo.processInfo.environment["EDITION"] ?? "Kit"
let common: [Target.Dependency] = ["Core"]

extension Target.Dependency {
    static let core: Self = "Core"
}

func shared() -> [Target.Dependency] {
    ["Core"]
}

let package = Package(
    name: "Shop",
    dependencies: [.package(url: "https://example.com/lottie-ios", from: "4.0.0")],
    targets: [
        // Read completely.
        .target(name: "Core"),
        .target(name: "Empty", dependencies: []),
        .testTarget(name: "CoreTests", dependencies: ["Core", .target(name: "Empty"), .byName(name: core)]),
        .target(
            name: "Animation",
            dependencies: [
                .product(name: "Lottie", package: "lottie-ios", condition: .when(platforms: [.iOS])),
            ] + [.target(name: "\(core)")]
        ),
        .target(name: "Chosen", dependencies: edition == "Pro" ? ["Core"] : []),
        // Not read, or only in part.
        .target(name: "Named", dependencies: common),
        .target(name: "Joined", dependencies: ["Empty"] + common),
        .target(name: "Member", dependencies: [.core]),
        .target(name: "Called", dependencies: shared()),
        .target(name: "Suffix", dependencies: [.target(name: "Core" + edition)]),
        .target(name: "Mapped", dependencies: ["Core"].map { .target(name: $0) }),
    ]
)
