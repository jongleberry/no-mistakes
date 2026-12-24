import Foundation

public struct ClientA {
    public init() {}
    public func fetchOther() async throws {
        var req = URLRequest(url: URL(string: "/api/other/1")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
