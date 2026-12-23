import Foundation

public struct Client095 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/95")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
