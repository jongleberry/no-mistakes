// swift-tools-version: 6.0
import PackageDescription

let decoy = Package(name: "Decoy", targets: [.target(name: "Lib", path: ".")])
let package: Package = .init(name: "Example", targets: [.testTarget(name: "ClockTests")])
