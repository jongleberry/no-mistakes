import Vapor
import Foundation
func registerFallback() {
    let router = existing ?? Router()
    router.get(path) { _ in "ok" }
    let session = injected ?? URLSession.shared
    session.data(from: url)
}
