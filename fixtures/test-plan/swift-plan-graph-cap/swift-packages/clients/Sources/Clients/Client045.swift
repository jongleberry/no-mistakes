import Foundation

public struct Client045 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/45")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
