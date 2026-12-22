import Vapor
import Foundation
func registerChoice() {
    let router = flag ? otherRouter : Router()
    router.get(path) { _ in "ok" }
    let session = flag ? URLSession.shared : other
    session.data(from: url)
}
