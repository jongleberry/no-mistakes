import Foundation
import CoreModels

public struct OrderClient {
    public init() {}
    public func fetchOrder() async throws {
        var req = URLRequest(url: URL(string: "/api/orders/42")!)
        req.httpMethod = "GET"
        _ = try await URLSession.shared.data(for: req)
    }
}
