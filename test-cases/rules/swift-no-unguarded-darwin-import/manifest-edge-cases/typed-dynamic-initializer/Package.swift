// swift-tools-version: 6.0
import PackageDescription

let decoy = Package(name: "Decoy", targets: [.target(name: "Lib", path: ".")])
func create() -> Package { Package(name: "Example", targets: [.testTarget(name: "ClockTests")]) }
let package: Package = create()
