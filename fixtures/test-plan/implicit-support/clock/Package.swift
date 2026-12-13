// swift-tools-version: 6.0
import PackageDescription
let package = Package(name: "Clock", targets: [
    .testTarget(name: "ClockChecks"),
    .testTarget(name: "MoreChecks", path: "Custom/MoreChecks")
])
