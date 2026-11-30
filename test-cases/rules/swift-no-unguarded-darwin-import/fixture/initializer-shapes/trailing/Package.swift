// swift-tools-version: 6.0
import PackageDescription

func configure(_ package: Package, _ update: (Package) -> Void) -> Package {
    update(package)
    return package
}

let package = configure(Package(name: "Configured", targets: [.testTarget(name: "ClockTests")])) {
    $0.targets = []
}
