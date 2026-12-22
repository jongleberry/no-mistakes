import Vapor
import Foundation
func registerClosure() {
    let router = { return Router() }()
    router.get(path) { _ in "ok" }
    let session = { return URLSession(configuration: .default) }()
    session.data(from: url)
}
