// swift-tools-version:5.9
import PackageDescription

enum Names {
    static let palette = "Palette"
    static let colors = "Colors"
}

let package = Package(
    name: "Palette",
    products: [.library(name: "Palette", targets: [Names.palette, Names.colors])],
    targets: [
        .target(name: "Palette"),
        .target(name: "Colors"),
    ]
)
