import Foundation

public struct Client017 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/17")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
