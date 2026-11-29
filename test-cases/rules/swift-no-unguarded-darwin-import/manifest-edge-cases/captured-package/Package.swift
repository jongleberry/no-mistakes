// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Example", targets: [.testTarget(name: "ClockTests", path: "OldTests")])
func relocate() {
    package.targets = [.testTarget(name: "ClockTests", path: "MovedTests")]
}
relocate()
