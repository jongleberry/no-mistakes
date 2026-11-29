// swift-tools-version: 6.0
import PackageDescription

func unrelated() -> Package {
    Package(name: "Decoy", targets: [.testTarget(name: "DecoyTests")])
}

/* A nested comment hides the fake initializer.
    /* Nested note. */
    let decoy = Package(name: "Comment")
*/
let package = Package(name: "Example", targets: [.testTarget(name: "ExampleTests")])
let targetCount = package.targets.count
let groupedCount = ((package).targets).count
let escapedCount = `package`.`targets`.`count`
let other = unrelated()
other.targets = [.testTarget(name: "UnrelatedTests")]

let unusedFactory = { Package(name: "ClosureDecoy") }
