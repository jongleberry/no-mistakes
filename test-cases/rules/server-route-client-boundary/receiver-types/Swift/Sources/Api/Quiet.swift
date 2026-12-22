import Foundation
import Vapor

class LocalHandler {
    static let shared: Cache = .shared
    let client: Cache = .shared
    var next: LocalHandler
    var router: Store
    func run(other: LocalHandler, local: Store, cache: Cache) {
        self.next.client.data(from: url)
        (other).client.data(from: url)
        other.next.next.client.data(from: url)
        Api.LocalHandler.shared.data(from: url)
        handlers.forEach { (h: LocalHandler) in h.client.data(from: url) }
        self.next.router.get(path) { _ in "ok" }
        (other).router.get(path) { _ in "ok" }
        handlers.forEach { (h: LocalHandler) in h.router.get(path) { _ in "ok" } }
        let localRouter: Store = makeRouter()
        localRouter.get(path) { _ in "ok" }
        let built: Store = factory.build()
        built.get(path) { _ in "ok" }
        let session: Cache = makeSession()
        session.data(from: url)
        local.get(path) { _ in "ok" }
        cache.data(from: url)
    }
}
