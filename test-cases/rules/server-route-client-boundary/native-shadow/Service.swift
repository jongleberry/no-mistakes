import Foundation

final class Service {
    let client: URLSession = .shared
    func load(client: Cache, url: URL) async throws {
        _ = client.data(from: url)
        _ = try await self.client.data(from: url)
    }
}
