public class Meter: BaseMeter, Instrument {
    public override func restart() {}
    public override var scale: Int { 1 }
    public func calibrate() {}
    public var level: Int { 2 }
    public func resetDial() {}
    public func displayDial() {}
    public func untouched() {}
}
public struct LocalPacket {
    public let reading: Int
}
extension LocalPacket: Codable {}
extension RemotePacket: Encodable {}
public struct ConsolePanel: CustomStringConvertible {
    public var description: String { "panel" }
}
