import Vapor

struct Routes {
    let app: Application
    func register(app: Cache) {
        self.app.get("items") { _ in "ok" }
    }
}
