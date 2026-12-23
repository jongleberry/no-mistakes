import Foundation

public struct ClientB {
    public init() {}
    public func fetchItem() async throws {
        var req = URLRequest(url: URL(string: "/api/items/1")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
