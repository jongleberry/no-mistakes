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
func logSwitch(_ value: String) {
    switch value {
    case let package: print(package)
    }
}
func logTuple(_ value: (String, Int)) {
    switch value {
    case let (package, _): print(package)
    }
}
func logOptional(_ value: String?) {
    switch value {
    case .some(let package) where !package.isEmpty: print(package)
    default: break
    }
}
func logError(_ operation: () throws -> Void) {
    do { try operation() } catch let package { print(package) }
}

struct Wrapper {
    let package: String
}
print(Wrapper(package: "other").package)
if package.targets.isEmpty, let package = detail {
    print(package)
}
func logAfterStatement() {
    let package = "local"
    print("before")
    print(package)
}

let logCapture = { [package = "log"] in print(package) }
func logConditions() {
    if let package = detail, !package.isEmpty { print(package) }
    while let package = detail, !package.isEmpty { break }
    guard let package = detail, !package.isEmpty else { return }
    print(package)
}
