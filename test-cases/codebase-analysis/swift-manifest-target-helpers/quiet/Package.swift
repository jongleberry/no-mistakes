// swift-tools-version:5.9
import Foundation
import PackageDescription

let isCI = ProcessInfo.processInfo.environment["CI"] != nil

// Every target in these functions is written as a literal.
func tests() -> [Target] {
    var targets: [Target] = [.testTarget(name: "CoreTests", dependencies: ["Core"])]
    let isNightly = ProcessInfo.processInfo.environment["NIGHTLY"] != nil
    if isNightly {
        targets.append(.testTarget(name: "NightlyTests", dependencies: ["Core"]))
    } else {
        targets += [.testTarget(name: "SmokeTests", dependencies: ["Core"])]
    }
    return targets
}

func tools() -> [Target] {
    // Runs on every machine.
    [.testTarget(name: "ToolTests", dependencies: ["Core"])]
}

#if os(Linux)
func platform() -> [Target] {
    [.testTarget(name: "LinuxTests", dependencies: ["Core"])]
}
#else
func platform() -> [Target] {
    [.testTarget(name: "AppleTests", dependencies: ["Core"])]
}
#endif

func checks() -> [Target] {
    guard isCI else { return [] }
    var targets = tools()
    targets.append(contentsOf: [.testTarget(name: "LintTests", dependencies: ["Core"])] + platform())
    return targets
}

func systems() -> [Target] {
    var targets = [Target]()
    #if os(Linux)
    targets.append(.testTarget(name: "GlibcTests", dependencies: ["Core"]))
    #else
    targets.append(.testTarget(name: "DarwinTests", dependencies: ["Core"]))
    #endif
    let extra: [Target]
    if isCI {
        extra = [.testTarget(name: "SlowTests", dependencies: ["Core"])]
    } else {
        print("Slow tests are skipped")
        extra = []
    }
    return targets + extra
}

// One target takes its name from the call, the others are literals.
func suite(_ name: String) -> [Target] {
    [.testTarget(name: "\(name)Tests", dependencies: ["Core"])] + tests()
}

func choice() -> [Target] {
    isCI ? [.testTarget(name: "RemoteTests", dependencies: ["Core"])] : []
}

func level(_ name: String) -> [Target] {
    switch name {
    case "all":
        return [.testTarget(name: "AllTests", dependencies: ["Core"])]
    default:
        return []
    }
}

// The targets are in a constant, which only a block returns.
func gates() -> [Target] {
    let all: [Target] = [.testTarget(name: "GateTests", dependencies: ["Core"])]
    if isCI { return all } else { return [] }
}

func stages(_ name: String) -> [Target] {
    let all: [Target] = [.testTarget(name: "StageTests", dependencies: ["Core"])]
    switch name {
    case "all":
        return all
    default:
        return []
    }
}

func only(_ name: String) -> [Target] {
    isCI ? [.testTarget(name: "\(name)Tests", dependencies: ["Core"])] : []
}

// These name dependencies, not targets.
enum Names {
    static let core = "Core"
}

extension Target.Dependency {
    static var core: Self { .target(name: Names.core) }
    static let base = Self.target(name: Names.core)

    static func module(_ name: String) -> Self { .target(name: name) }
    static func modules(_ names: [String]) -> [Self] { names.map { .target(name: $0) } }
}

var shared: [Target.Dependency] = []
shared.append(.target(name: Names.core))
var listed = [Target.Dependency]()
listed += [.target(name: Names.core)]

let dependency: (String) -> Target.Dependency = { .target(name: $0) }
let named = { (name: String) -> Target.Dependency in .target(name: name) }

let package = Package(
    name: "Shop",
    targets: [.target(name: "Core")]
        + tests()
        + checks()
        + systems()
        + suite("Suite")
        + choice()
        + level("all")
        + gates()
        + stages("all")
        + only("Nightly")
)

if isCI {
    package.targets += tools()
}

// None of these adds a dependency to a target.
package.dependencies.append(.package(url: "https://example.com/lottie-ios", from: "4.0.0"))
var dependencies: [Target.Dependency] = []
dependencies.append("Core")
dependencies += ["Core"]

struct Module {
    var dependencies: [Target.Dependency]

    init(dependencies: [Target.Dependency]) {
        self.dependencies = dependencies
    }
}
