// swift-tools-version:5.9
import Foundation
import PackageDescription

let flavor = ProcessInfo.processInfo.environment["FLAVOR"] ?? "Store"
let names = ["Login", "Cart"]
let shared: [Target.Dependency] = [.target(name: flavor)]

func feature(_ name: String, uses dependencies: [Target.Dependency] = []) -> Target {
    .target(name: name, dependencies: ["Core"] + dependencies)
}

func looped(_ names: [String]) -> [Target] {
    var targets: [Target] = []
    for name in names {
        targets.append(.target(name: name))
    }
    return targets
}

func mapped(_ names: [String]) -> [Target] {
    names.map { .target(name: $0) }
}

func many(_ names: String...) -> [Target] {
    [.target(name: "Many"), .target(name: names[0])]
}

func twice(_ name: String) -> Target {
    .target(name: name)
}

func twice(_ name: String, path: String) -> Target {
    .target(name: name, path: path)
}

func endless(_ name: String) -> [Target] {
    endless(name + "s")
}

func unused(_ name: String) -> Target {
    .target(name: name)
}

func dependencies(_ name: String) -> [Target.Dependency] {
    [.target(name: name)]
}

func register(_ name: String) {
    package.targets.append(.target(name: name))
}

extension Target {
    static func screen(_ name: String) -> Target {
        .target(name: name)
    }
}

let package = Package(
    name: "Shop",
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
        feature("Profile"),
        feature(flavor),
        feature("Theme", uses: shared),
        feature("Icons", uses: dependencies("Core")),
        feature(name: "Wrong"),
        feature("Settings".lowercased()),
        twice("Twice"),
        .screen("Home"),
        .target(name: flavor),
        .target(name: "Flavor" + flavor),
        .target(name: "Local", dependencies: [.target(name: flavor)]),
    ] + looped(names)
        + mapped(names)
        + many("One", "Two")
        + endless("Tab")
        + names.map { feature($0) }
        + names.map(feature)
)

register("Reports")

for target in package.targets where target.isTest {
    target.dependencies.append(.target(name: flavor))
}

for name in names {
    package.targets.append(.testTarget(name: "\(name)Tests"))
}

#if os(Linux)
package.targets[0].dependencies.append("Shim")
package.targets[0].dependencies += ["Shim"]
#endif
