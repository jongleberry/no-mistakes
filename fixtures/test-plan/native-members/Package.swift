// swift-tools-version: 6.0
import PackageDescription
let package = Package(name: "Chronicle", targets: [
    .testTarget(name: "RootChecks", path: ".", exclude: ["Custom", "checks"]),
    .testTarget(name: "ExtraChecks", path: "Custom", exclude: ["Inputs"], sources: ["Compiled", "Inputs"])
])
