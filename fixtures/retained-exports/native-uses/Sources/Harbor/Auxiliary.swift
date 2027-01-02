public struct Auxiliary {}
extension Auxiliary: Gauge {
    public func calibrateAuxiliary() {}
    public var level: Int { 1 }
    public func calibrate() {}
}
extension CustomDebugStringConvertible {
    func describePanel() {}
}
public struct Dial: CustomDebugStringConvertible {
    public var debugDescription: String { "dial" }
}
