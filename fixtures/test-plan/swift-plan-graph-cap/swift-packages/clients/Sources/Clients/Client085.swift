import Foundation

public struct Client085 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/85")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
