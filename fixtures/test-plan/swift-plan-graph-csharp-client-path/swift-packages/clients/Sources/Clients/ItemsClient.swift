import Foundation

public struct ItemsClient {
    public init() {}
    public func fetchItem() async throws {
        var req = URLRequest(url: URL(string: "/api/items/1")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
