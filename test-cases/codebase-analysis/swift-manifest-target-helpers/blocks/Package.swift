// swift-tools-version:5.9
import Foundation
import PackageDescription

let isCI = ProcessInfo.processInfo.environment["CI"] != nil
let regions = ["eu", "us"]

// A block uses the constant or the argument that holds the targets.
func mapped() -> [Target] {
    let all: [Target] = [.testTarget(name: "MappedTests", dependencies: ["Core"])]
    return regions.flatMap { _ in all }
}

func scoped() -> [Target] {
    let all: [Target] = [.testTarget(name: "ScopedTests", dependencies: ["Core"])]
    do { return all }
}

func looped() -> [Target] {
    let all: [Target] = [.testTarget(name: "LoopedTests", dependencies: ["Core"])]
    while true { return all }
}

func gated(_ targets: [Target]) -> [Target] {
    if isCI { return targets } else { return [] }
}

func nested() -> [Target] {
    [.testTarget(name: "NestedTests", dependencies: ["Core"])]
}

let package = Package(
    name: "Shop",
    targets: [.target(name: "Core")]
        + mapped()
        + scoped()
        + looped()
        + gated([.testTarget(name: "GatedTests", dependencies: ["Core"])])
        + gated(nested())
)
