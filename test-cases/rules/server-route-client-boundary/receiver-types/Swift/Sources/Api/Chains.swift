import Foundation
import Vapor

class Handler {
    static let shared: URLSession = .shared
    let client: URLSession = .shared
    var next: Handler
    var router: Application
    func run(other: Handler) {
        self.next.client.data(from: url)
        (other).client.data(from: url)
        other.next.next.client.data(from: url)
        Api.Handler.shared.data(from: url)
        handlers.forEach { h in h.client.data(from: url) }
        self.next.router.get(path) { _ in "ok" }
        (other).router.get(path) { _ in "ok" }
        handlers.forEach { h in h.router.get(path) { _ in "ok" } }
        makeRouter().get(path) { _ in "ok" }
        factory.build().get(path) { _ in "ok" }
        makeSession().data(from: url)
    }
}
