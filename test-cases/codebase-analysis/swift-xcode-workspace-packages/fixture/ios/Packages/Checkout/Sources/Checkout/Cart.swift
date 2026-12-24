import Money

public struct Cart {
    public init() {}

    public func label() -> String {
        Price().label()
    }
}
