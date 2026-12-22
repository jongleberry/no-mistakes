enum Banner {
    static let title = isBeta ? "Beta" : "Release"
    static let subtitle = "Build \(buildNumber)"
    static let width = \Layout.width
    static let pattern = try! Pattern("[a-z]+")
}
