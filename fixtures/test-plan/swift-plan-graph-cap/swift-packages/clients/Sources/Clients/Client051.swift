import Foundation

public struct Client051 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/51")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
