public protocol Gauge {
    func calibrate()
    var level: Int { get }
}
public protocol Instrument: Gauge {
    func resetDial()
}
public extension Instrument {
    func displayDial() {}
}
public class BaseMeter {
    public func restart() {}
    public var scale: Int { 0 }
}
public struct RemotePacket {
    public let stamp: Int
}
