// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Example", targets: [.testTarget(name: "ClockTests", path: "OldTests")])
extension Package {
    func relocateTests() {
        targets = [.testTarget(name: "ClockTests", path: "MovedTests")]
    }
}

package.relocateTests()
