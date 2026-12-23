import Foundation

public struct Client091 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/91")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
