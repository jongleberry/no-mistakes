import Foundation

protocol ImageStore {
    func withConnection<T>(_ body: (ImageLink) async throws -> T) async throws -> T
}

final class ImageCache {
    let store: ImageStore

    init(store: ImageStore) {
        self.store = store
    }

    func load(name: String) async throws -> Data {
        try await store.withConnection { link in
            try await link.read(name)
        }
    }
}
