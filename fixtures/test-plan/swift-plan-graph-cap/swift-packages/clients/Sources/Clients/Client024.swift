import Foundation

public struct Client024 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/24")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
