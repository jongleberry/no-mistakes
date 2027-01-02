public struct Plain {
    public func calibrate() {}
    public let stamp: Int
}
public struct Ticket: Sendable {}
extension Ticket {
    public static func unusedFactory() -> Int { 0 }
}
