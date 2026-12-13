// swift-tools-version: 6.0
import PackageDescription
let extraPath = "Other"
let package = Package(name: "Echo", targets: [
    .testTarget(name: "ClockChecks", path: "Specs"),
    .testTarget(name: "Extra", path: extraPath)
])
