// swift-tools-version: 5.9
import PackageDescription
let package = Package(name: "Atlas", targets: [
    .target(name: "Ink"),
    .target(name: "Atlas", dependencies: ["Ink"])
])
