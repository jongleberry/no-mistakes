// swift-tools-version:5.9
import Foundation
import PackageDescription

let edition = ProcessInfo.processInfo.environment["EDITION"] ?? "Shop"

// These name a target that is declared below. They declare nothing.
let core: Target.Dependency = .target(name: "Core")
var shared: [Target.Dependency] = []
shared.append(.target(name: "Kit"))

extension Target.Dependency {
    static let theme: Self = .target(name: "Theme")
}

struct Module {
    let name: String
    let parts: [Target.Dependency]
}

let modules = [Module(name: "Api", parts: [.target(name: "Kit")])]

func feature(_ name: String, uses parts: [Target.Dependency]) -> Target {
    .target(name: name, dependencies: parts)
}

// These are targets, although the name of the list says something else.
var testDependencies: [Target] = [.target(name: "Mocks")]
testDependencies.append(.testTarget(name: "MocksTests", dependencies: ["Mocks"]))
for name in ["Kit", "Theme"] {
    testDependencies.append(.target(name: name + "Mocks"))
}

var extraDependencies: [PackageDescription.Target] = []
var moreDependencies = Array<Target>()
for name in ["Kit", "Theme"] {
    extraDependencies.append(.target(name: name + "Extras"))
    moreDependencies += [.target(name: name + "Samples")]
}

let package = Package(
    name: "Shop",
    targets: [
        .target(name: "Core", exclude: ["Drafts"], sources: ["Prices", "Drafts"]),
        .target(name: "Kit", exclude: ["Drafts"]),
        .target(name: "Theme", sources: ["Colors"]),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
        .testTarget(name: "KitTests", dependencies: ["Kit"]),
        .testTarget(name: "ThemeTests", dependencies: ["Theme"]),
        feature(edition, uses: [.target(name: "Core")]),
    ] + testDependencies + extraDependencies + moreDependencies
)
