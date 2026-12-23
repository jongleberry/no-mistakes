import Foundation

public struct Client047 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/47")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
