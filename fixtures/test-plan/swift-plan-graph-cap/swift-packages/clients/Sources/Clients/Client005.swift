import Foundation

public struct Client005 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/5")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
