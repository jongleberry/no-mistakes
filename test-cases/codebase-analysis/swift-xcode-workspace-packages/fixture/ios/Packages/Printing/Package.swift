// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Printing",
    products: [],
    targets: [
        .target(name: "KioskPrinter"),
        .testTarget(name: "KioskPrinterTests", dependencies: ["KioskPrinter"]),
    ]
)
