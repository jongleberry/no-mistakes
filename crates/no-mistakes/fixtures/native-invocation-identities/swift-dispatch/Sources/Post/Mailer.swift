public struct Mailer {
    public init(id: Int) {}
    public init(to address: String) {}
    public func send(to address: String) {}
    public func send(id: Int) {}
    public static func ready() {}
    public static func check() { Self.ready() }
}

public struct Queue {
    public init() {}
    public func send(to address: String) {}
    public static func ready() {}
}

public func check() {}
public typealias Callback = () -> Void
