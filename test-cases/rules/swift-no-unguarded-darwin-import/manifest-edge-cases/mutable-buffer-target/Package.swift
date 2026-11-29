// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Example", targets: [.testTarget(name: "ClockTests", path: "OldTests")])
package.targets.withContiguousMutableStorageIfAvailable { buffer in
    buffer[0] = .testTarget(name: "ClockTests", path: "MovedTests")
}
