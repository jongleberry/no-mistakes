import Vapor

func registerItemRoutes(_ app: Application) {
    app.get("api", "items") { _ in
        "ok"
    }
}
