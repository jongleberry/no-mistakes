import Foundation
func load(url: URL) async throws {
    let session = wrap(URLSession.shared)
    _ = try await session.data(from: url)
}
