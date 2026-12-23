import Foundation

public struct Client192 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/192")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
