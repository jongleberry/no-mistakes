enum Slug {
    static let separator = "-"

    static func join(_ parts: [String]) -> String {
        parts.joined(separator: separator)
    }
}
