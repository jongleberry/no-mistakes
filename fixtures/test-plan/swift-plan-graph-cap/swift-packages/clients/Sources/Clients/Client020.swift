import Foundation

public struct Client020 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/20")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
