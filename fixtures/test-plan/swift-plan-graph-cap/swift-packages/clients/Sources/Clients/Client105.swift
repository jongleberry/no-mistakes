import Foundation

public struct Client105 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/105")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
