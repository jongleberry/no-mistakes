// swift-tools-version: 6.0
import PackageDescription
let day = "Tests/Day"
let night = "Tests/Night"
let package = Package(name: "Bell", targets: [
    .testTarget(name: "Day", path: day),
    .testTarget(name: "Night", path: night)
])
