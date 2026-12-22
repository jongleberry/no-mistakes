import Foundation

struct DeclaredWrapper {
    init(_ session: URLSession) {}
    func data(from url: URL) async throws {}
}

final class QuietService {
    let member = DeclaredWrapper(URLSession.shared)

    func load(url: URL) async throws {
        let local = DeclaredWrapper(URLSession.shared)
        let cache = ExternalCache()
        _ = try await local.data(from: url)
        _ = try await self.member.data(from: url)
        _ = try await cache.data(from: url)
    }

    func lookup() {
        makeCache().get(42) { value in value }
        makeCache().get(true) { value in value }
        makeCache().get(false) { value in value }
        makeCache().get(3.14) { value in value }
        makeCache().get(-1) { value in value }
    }
}
