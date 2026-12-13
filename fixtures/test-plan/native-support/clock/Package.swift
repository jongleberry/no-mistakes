// swift-tools-version: 6.0
import PackageDescription
let package = Package(name: "Quartz", targets: [
    .target(name: "Quartz"),
    .testTarget(name: "QuartzChecks", dependencies: ["Quartz"]),
])
