public struct TestOnlyToken {
    public init() {}
}

internal func internalTestHelper() -> Int {
    1
}

public struct AliasedTestOnly {
    public init() {}
}

public typealias TestOnlyAlias = AliasedTestOnly

public struct ProdModel {
    public init() {
        _ = sameFileHelper() + fileLocalOnly()
    }
}

public func sameFileHelper() -> Int {
    2
}

public struct PlatformHook {
    public init() {}
}

// no-mistakes-disable-next-line production-exports-only-used-by-tests -- intentional test seam
public struct SuppressedModel {
    public init() {}
}

public struct UnusedModel {
    public init() {}
}

private func fileLocalOnly() -> Int {
    3
}
