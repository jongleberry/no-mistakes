import Vapor
import Foundation
func registerInit() {
    let router = Router.init()
    router.get(path) { _ in "ok" }
    let session = URLSession.init(configuration: .default)
    session.data(from: url)
}
