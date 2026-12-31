private typealias Alias = SharedRecord

extension Alias {
    func describeAlias() -> String { sharedToken }
}

private struct LocalValue {}
private typealias LocalAlias = LocalValue

extension LocalAlias {
    func localAliasMethod() {}
}
