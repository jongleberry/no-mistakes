// swift-tools-version:5.9
import PackageDescription

// The folder that the first literal of `"../Modules/" + folder` names.
let package = Package(
    name: "Modules",
    products: [.library(name: "Colors", targets: ["Colors"])],
    targets: [.target(name: "Colors")]
)
