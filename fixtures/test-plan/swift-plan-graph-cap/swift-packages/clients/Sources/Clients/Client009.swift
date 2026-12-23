import Foundation

public struct Client009 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/9")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
