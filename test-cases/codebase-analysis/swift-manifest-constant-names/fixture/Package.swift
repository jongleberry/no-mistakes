// swift-tools-version:5.9
import PackageDescription

let login = "Login"
let loginTests = "\(login)Tests"
let profile: String = "Profile"
let prefix = "Feature"
var search = "Search"
#if os(Linux)
let storage = "FileStorage"
#else
let wishlist = "Wishlist", storage = "KeychainStorage"
#endif
let block = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
let wide = block + block
let wider = "\(wide)\(wide)"
let widest = wide + wide

enum Names {
    static let cart = "Cart"
}

func feature(_ login: String) -> Target {
    .target(name: login, dependencies: ["Core"])
}

var extra: [Target] = []
do {
    let login = "LoginKit"
    extra.append(.target(name: login))
}

let package = Package(
    name: "Shop",
    products: [
        .library(name: login, targets: [login]),
    ],
    targets: [
        .target(name: "Core"),
        .testTarget(name: "CoreTests", dependencies: ["Core"]),
        .target(name: login, dependencies: ["Core"]),
        .testTarget(name: loginTests, dependencies: [.byName(name: login)]),
        .target(name: prefix + profile, dependencies: ["Core"]),
        .testTarget(name: "\(prefix)\(profile)Tests", dependencies: [.target(name: prefix + profile)]),
        .target(name: search, dependencies: ["Core"]),
        .target(name: storage, dependencies: ["Core"]),
        .target(name: login.uppercased(), dependencies: ["Core"]),
        .target(name: Names.cart, dependencies: ["Core"]),
        .target(name: "Re" + "ports", dependencies: ["Core"]),
        .target(name: prefix - login, dependencies: ["Core"]),
        .target(name: wishlist, dependencies: ["Core"]),
        .target(name: wider, dependencies: ["Core"]),
        .target(name: widest, dependencies: ["Core"]),
        .target(name: "Shared", path: login),
        feature("Cart"),
    ]
)
