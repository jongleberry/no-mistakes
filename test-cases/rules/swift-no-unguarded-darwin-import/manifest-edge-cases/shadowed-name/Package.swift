// swift-tools-version: 6.0
import PackageDescription

let package = Package(name: "Example", targets: [
    .target(name: "Lib"),
    .testTarget(name: "ClockTests")
])

func log(package: String) { print(package) }
func logExternal(package label: String) { print(label) }
func logLocal() { let package = "local"; print(package) }
let callback = { (package: String) in print(package) }
for package in ["loop"] { print(package) }
let detail: String? = "detail"
if let package = detail { print(package) }
func logGuard() {
    guard let package = detail else { return }
    print(package)
}
