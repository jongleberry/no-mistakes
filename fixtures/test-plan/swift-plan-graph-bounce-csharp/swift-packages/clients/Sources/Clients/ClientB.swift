import Foundation

public struct ClientB {
    public init() {}
    public func fetchDirectProxy() async throws {
        var req = URLRequest(url: URL(string: "/api/proxy/items")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
