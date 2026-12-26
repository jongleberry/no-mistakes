// swift-tools-version: 5.9
import PackageDescription

let package = Package(name: "VendorCase", targets: [
    .binaryTarget(name: "Prebuilt", path: "Prebuilt.xcframework"),
    .binaryTarget(name: "Alternate", path: "Alternate.xcframework"),
    .target(name: "Consumer", dependencies: ["Prebuilt", "Alternate"])
])
