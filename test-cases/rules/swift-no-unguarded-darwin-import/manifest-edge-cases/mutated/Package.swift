// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Example", targets: [.testTarget(name: "OldTests")])
package.targets = [.testTarget(name: "NewTests")]
