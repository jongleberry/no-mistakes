import Foundation

public struct Client183 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/183")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
