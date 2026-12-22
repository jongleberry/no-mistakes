let shared: URLSession = .shared
class Handler {
    func run(session: URLSession, maybeCache: Cache?, url: URL, flag: Bool) async throws {
        if let session = maybeCache {
            session.data(from: url)
        } else {
            _ = try await session.data(from: url)
        }
        if flag {
            let session = Cache()
            session.data(from: url)
        } else {
            _ = try await session.data(from: url)
        }
        _ = try await shared.data(from: url)
    }
}
