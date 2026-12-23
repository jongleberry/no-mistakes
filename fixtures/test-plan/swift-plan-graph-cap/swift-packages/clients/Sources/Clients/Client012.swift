import Foundation

public struct Client012 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/12")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
