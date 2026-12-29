// swift-tools-version: 5.9
import PackageDescription
let package = Package(name: "Ink", targets: [
    .testTarget(name: "InkTests", resources: [.copy("shade.txt")]),
    .testTarget(name: "PaperTests", resources: [.process("Samples")])
])
