// swift-tools-version: 6.0
import PackageDescription
let alphaSources = ["Alpha.swift"]
let otherSources = ["Other.swift"]
let extraSources = ["Regression.swift"]
let regressionPath = "Smoke/Tests/Regression"
let package = Package(name: "Dial", targets: [
    .testTarget(name: "DialChecks", exclude: ["Fixtures"]),
    .testTarget(name: "ClockChecks", path: "Cases"),
    .testTarget(name: "Main", path: "Tests", exclude: ["DialChecks", "Unit"]),
    .testTarget(name: "Extras", path: "Custom/" + "Extras"),
    .testTarget(name: "Unit"),
    .testTarget(name: "Smoke", path: "Smoke", sources: ["Smoke.swift"]),
    .testTarget(name: "Regression", path: regressionPath),
    .testTarget(name: "AlphaChecks", path: "Checks", sources: alphaSources),
    .testTarget(name: "BetaChecks", path: "Checks", sources: ["Beta.swift"]),
    .testTarget(name: "OtherChecks", path: "Checks", sources: otherSources),
    .testTarget(name: "MoreChecks", path: "More", sources: ["Core.swift"] + extraSources)
])
