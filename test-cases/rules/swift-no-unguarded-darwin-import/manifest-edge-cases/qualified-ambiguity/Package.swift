// swift-tools-version: 6.0
import PackageDescription

let decoy = Package(name: "Decoy", targets: [.target(name: "Lib", path: ".")])
let package = PackageDescription /* module */ .Package(name: "Example", targets: [.testTarget(name: "ClockTests")])
