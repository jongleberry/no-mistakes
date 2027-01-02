public struct Tide: Codable {
    public let depth: Int
    public var doubled: Int { depth * 2 }
    public let phase: Int
    public static let spare = 0
}

public func preview(_ tide: Tide) -> Int { tide.doubled }
