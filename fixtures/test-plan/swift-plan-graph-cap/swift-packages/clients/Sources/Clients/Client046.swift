import Foundation

public struct Client046 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/46")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
