#if DEBUG
public struct SplitBox {
#else
public struct SplitBox: Sendable {
#endif
    public let splitTitle = "split"

    public func run() {
        let splitFallbackToken = "x"
        _ = splitFallbackToken
    }
}
