// swift-tools-version: 5.9
import PackageDescription

let package = Package(name: "DispatchSample", targets: [
    .target(name: "Post"),
    .target(name: "Other"),
    .target(name: "Mirror"),
    .target(name: "Extras", dependencies: ["Post"]),
    .target(name: "Inbox", dependencies: ["Post", "Extras", "Mirror"])
])
