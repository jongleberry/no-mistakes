import Foundation

public struct Client036 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/36")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
