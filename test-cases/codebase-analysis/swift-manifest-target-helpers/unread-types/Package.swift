// swift-tools-version:5.9
import Foundation
import PackageDescription

let names = ["Login", "Cart"]
let extra: [Target] = names.map { .target(name: $0) }
let isEmpty = names.isEmpty
let optional: [Target]? = extra

// Each function has a target that cannot be read, most beside a literal one.
func looped() -> [Target] {
    var targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    for name in names {
        targets.append(.testTarget(name: "\(name)Tests"))
    }
    return targets
}

func appended() -> [Target] {
    var targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    targets += extra
    return targets
}

func called() -> [Target] {
    var targets = looped()
    targets.append(.testTarget(name: "CoreTests", dependencies: ["Core"]))
    return targets
}

func passed() -> [Target] {
    var targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    let count = fill(&targets)
    print(count)
    return targets
}

func fill(_ targets: inout [Target]) -> Int {
    targets.append(contentsOf: extra)
    return targets.count
}

func mapped() -> [Target] {
    if names.isEmpty { return [.testTarget(name: "CoreTests", dependencies: ["Core"])] }
    return names.map { .target(name: $0) }
}

func nested() -> [Target] {
    var targets = nested()
    targets.append(.testTarget(name: "CoreTests", dependencies: ["Core"]))
    return targets
}

#if os(Linux)
func platform() -> [Target] {
    [.testTarget(name: "CoreTests", dependencies: ["Core"])]
}
#else
func platform() -> [Target] {
    names.map { .target(name: $0) }
}
#endif

func computed() -> [Target] {
    var targets: [Target] { names.map { .target(name: $0) } }
    return targets
}

func closure() -> [Target] {
    var targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    let add = { targets.append(contentsOf: extra) }
    add()
    return targets
}

func renamed() -> [Target] {
    var targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    targets[0].dependencies.append(contentsOf: names.map { .target(name: $0) })
    return targets
}

func outside() -> [Target] {
    package.targets += extra
    return [.testTarget(name: "CoreTests", dependencies: ["Core"])]
}

func local() -> [Target] {
    func more() -> [Target] { extra }
    return [.testTarget(name: "CoreTests", dependencies: ["Core"])] + more()
}

func partly(_ flavor: String) -> [Target] {
    let targets: [Target] = [isEmpty ? .target(name: flavor) : .testTarget(name: "CoreTests")]
    return targets
}

func shadowed() -> [Target] {
    let targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    if let targets = optional {
        return targets
    }
    return targets
}

func hidden(_ name: String) -> [Target] {
    [.target(name: name, dependencies: names.map { .target(name: $0) })] + variant(name)
}

func variant(_ name: String) -> [Target] {
    isEmpty ? [.testTarget(name: "\(name)Tests")] : []
}

extension Target {
    static func screen(_ name: String) -> Self {
        .target(name: name)
    }
}

let test: (String, [Target.Dependency]) -> Target = { .testTarget(name: $0 + "Tests", dependencies: $1) }
let made = { (name: String, uses: [Target.Dependency]) -> Target in .target(name: name, dependencies: uses) }

let package = Package(
    name: "Shop",
    targets: [
        .target(name: "Core"),
        .screen("Home"),
        test("Core", ["Core"]),
        made("Theme", []),
    ] + looped()
        + appended()
        + called()
        + passed()
        + mapped()
        + nested()
        + platform()
        + computed()
        + closure()
        + renamed()
        + outside()
        + local()
        + partly(names[0])
        + shadowed()
        + hidden("Kit")
)
