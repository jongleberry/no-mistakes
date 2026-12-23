import Foundation

public struct Client007 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/7")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
