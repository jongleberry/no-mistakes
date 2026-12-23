import Foundation

public struct Client172 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/172")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
