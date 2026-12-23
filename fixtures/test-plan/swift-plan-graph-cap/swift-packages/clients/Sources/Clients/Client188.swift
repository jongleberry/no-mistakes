import Foundation

public struct Client188 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/188")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
