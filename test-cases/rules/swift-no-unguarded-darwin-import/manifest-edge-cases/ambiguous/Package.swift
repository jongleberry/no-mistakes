// swift-tools-version: 6.0
import PackageDescription

let first = Package(name: "First", targets: [.testTarget(name: "FirstTests")])
let second = (Package(name: "Second", targets: [.testTarget(name: "SecondTests")]))
