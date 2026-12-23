import Foundation

public struct Client040 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/40")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
