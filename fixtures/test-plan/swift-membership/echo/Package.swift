// swift-tools-version: 6.0
import PackageDescription
let extraPath = "Other"
let sparePath = "Custom"
let localSources = ["Remote", "Spare"]
let localPath = "Tests"
let remotePath = "Tests/Local"
let package = Package(name: "Echo", targets: [
    .target(name: "Base"),
    .target(name: "Store"),
    .testTarget(name: "ClockChecks", path: "Specs"),
    .testTarget(name: "Local", dependencies: ["Base"], path: localPath, sources: localSources),
    .testTarget(name: "Spare", path: sparePath),
    .testTarget(name: "Remote", dependencies: ["Store"], path: remotePath),
    .testTarget(name: "Extra", path: extraPath)
])
