// swift-tools-version: 5.9
import PackageDescription
let first = ["First.swift"]
let second = ["Second.swift"]
let package = Package(name: "Owner", targets: [
    .testTarget(name: "Alpha", path: "Checks", sources: first),
    .testTarget(name: "Beta", path: "Checks", sources: second),
    .testTarget(name: "Consumer", dependencies: ["Beta"])
])
