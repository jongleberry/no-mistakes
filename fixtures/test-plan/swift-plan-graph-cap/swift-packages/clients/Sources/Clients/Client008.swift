import Foundation

public struct Client008 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/8")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
