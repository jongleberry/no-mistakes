import Foundation

public struct ClientC {
    public init() {}
    public func fetchHelperProxy() async throws {
        var req = URLRequest(url: URL(string: "/api/proxy/helper/items")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
