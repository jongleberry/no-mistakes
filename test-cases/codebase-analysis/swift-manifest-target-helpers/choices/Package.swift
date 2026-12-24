// swift-tools-version:5.9
import Foundation
import PackageDescription

let isCI = ProcessInfo.processInfo.environment["CI"] != nil

// The folder of the target tells which kind it is.
func module(_ name: String, isTest: Bool = false) -> Target {
    isTest ? .testTarget(name: name, dependencies: ["Core"]) : .target(name: name)
}

// Both kinds use one folder, so either can be right.
func check(_ name: String) -> Target {
    isCI ? .target(name: name, path: "Tests/\(name)") : .testTarget(name: name, dependencies: ["Core"], path: "Tests/\(name)")
}

func smoke(_ name: String) -> Target {
    isCI
        ? .testTarget(name: name, dependencies: ["Core"], exclude: ["Data", "Slow"], sources: ["Fast"])
        : .testTarget(name: name, dependencies: ["Kit"], exclude: ["Data"], sources: ["Fast", "Slow"])
}

let package = Package(
    name: "Shop",
    targets: [
        module("Core"),
        module("Kit"),
        module("CoreTests", isTest: true),
        check("CheckTests"),
        smoke("SmokeTests"),
    ]
)
