// swift-tools-version: 5.9
import PackageDescription
import Foundation

let package = Package(name: "Ink", targets: [
    ProcessInfo.processInfo.environment["COMPACT"] == "1"
        ? .testTarget(name: "InkTests",
            exclude: ["Samples/unused.txt", "Samples/Drafts", "Samples/shared.txt", "Raw/note.txt", "Raw/Old", "Skip"],
            resources: [.process("Samples"), .copy("Raw"), .process("Skip")])
        : .testTarget(name: "InkTests",
            exclude: ["Samples/unused.txt", "Samples/Drafts/note.txt", "Samples/Drafts/deleted.txt", "Raw/note.txt", "Raw/Old", "Skip"],
            resources: [.process("Samples"), .copy("Raw"), .process("Skip")]),
    .testTarget(name: "PaperTests")
])
