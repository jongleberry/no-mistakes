import Foundation

struct FakeCache {
    func data(from url: URL) -> String { url.absoluteString }
}

final class ShadowingCounter {
    let session: URLSession = .shared

    func ignoredStrings(url: URL) {
        let label = "URLSession"
        let config = URLSessionConfiguration.default
        _ = (label, config, url)
    }

    func shadowedByParam(session: FakeCache, url: URL) {
        _ = session.data(from: url)
    }

    func shadowedInInnerBlock(url: URL) async throws {
        if true {
            let session = FakeCache()
            _ = session.data(from: url)
        }
        _ = try await session.data(from: url)
    }
}
