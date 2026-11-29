// swift-tools-version: 6.0
import PackageDescription

let decoy = Package(name: "Decoy", targets: [.target(name: "Lib", path: ".")])
let enabled = true
let package = if enabled {
    Package(name: "App", targets: [.testTarget(name: "ClockTests", path: "Tests")])
} else {
    Package(name: "App", targets: [.testTarget(name: "ClockTests", path: "Tests")])
}
