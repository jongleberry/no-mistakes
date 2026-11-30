// swift-tools-version: 6.0
import PackageDescription

func makePackage() -> Package {
    Package(name: "Indirect", targets: [.testTarget(name: "ClockTests")])
}

let package: Package = makePackage()
