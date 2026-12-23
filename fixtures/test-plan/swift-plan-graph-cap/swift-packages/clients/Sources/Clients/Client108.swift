import Foundation

public struct Client108 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/108")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
