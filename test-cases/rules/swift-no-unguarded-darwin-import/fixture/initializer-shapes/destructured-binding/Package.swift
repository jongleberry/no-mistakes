// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Clock", targets: [.testTarget(name: "ClockTests")])
let (alternatePackage, token) = (Package(name: "Alternate"), 0)
