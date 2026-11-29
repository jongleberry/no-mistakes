// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Example", targets: [.testTarget(name: "ClockTests", path: "OldTests")])
let target = package.targets[0]
target.path = "MovedTests"
