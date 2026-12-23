import Foundation

public struct Client191 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/191")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
