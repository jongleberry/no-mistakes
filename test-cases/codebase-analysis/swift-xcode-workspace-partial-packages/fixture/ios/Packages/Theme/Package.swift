// swift-tools-version:5.9
import PackageDescription

func makeProducts() -> [Product] {
    ["Theme"].map { .library(name: $0, targets: [$0]) }
}

let package = Package(
    name: "Theme",
    products: makeProducts(),
    targets: [
        .target(name: "Theme"),
    ]
)
