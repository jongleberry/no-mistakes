import Foundation

public struct Client140 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/140")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
