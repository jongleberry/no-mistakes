// swift-tools-version:5.9
import PackageDescription

func makeProducts() -> [Product] {
    ["IconSet"].map { .library(name: $0, targets: [$0]) }
}

let package = Package(
    name: "Generated",
    products: makeProducts(),
    targets: [
        .target(name: "IconSet"),
    ]
)
