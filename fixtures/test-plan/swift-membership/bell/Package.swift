// swift-tools-version: 6.0
import PackageDescription
let day = "Tests/Day"
let night = "Tests/Night"
let checks = "Checks"
let smokeFiles = ["SmokeCheck.swift"]
let unitFiles = ["Other.swift"]
let package = Package(name: "Bell", targets: [
    .target(name: "Morning"),
    .target(name: "Evening"),
    .testTarget(name: "Smoke", dependencies: ["Morning"], path: checks, sources: smokeFiles),
    .testTarget(name: "UnitChecks", dependencies: ["Evening"], path: checks, sources: unitFiles),
    .testTarget(name: "Day", path: day),
    .testTarget(name: "Night", path: night)
])
