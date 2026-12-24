import Foundation

public struct Client082 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/82")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
