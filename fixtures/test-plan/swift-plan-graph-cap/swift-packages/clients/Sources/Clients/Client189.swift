import Foundation

public struct Client189 {
    public init() {}
    public func fetch() async throws {
        var req = URLRequest(url: URL(string: "/api/items/189")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
