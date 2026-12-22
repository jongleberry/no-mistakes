import Foundation
import Vapor

struct Network {
    class Parent { var inherited: URLSession = .shared }
    class Handler: Parent {
        let client: URLSession = .shared
        static let shared: URLSession = .shared
        func run(other: Handler, local: Local.Handler, url: URL) async throws {
            _ = try await other.client.data(from: url)
            _ = try await self.inherited.data(from: url)
            _ = try await Network.Handler.shared.data(from: url)
            _ = local.client.data(from: url)
        }
    }
}
struct Local {
    class Parent { var inherited: Cache }
    class Handler: Parent {
        let client: Cache = .shared
        static let shared: Cache = .shared
        func run(other: Handler, url: URL) {
            _ = other.client.data(from: url)
            _ = self.inherited.data(from: url)
            _ = Local.Handler.shared.data(from: url)
        }
    }
}
func register(app: Application) {
    app.get("items") { _ in "ok" }
}
