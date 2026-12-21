import Vapor

func registerItemRoutes(_ app: Application) {
    app.get("api", "swift-items", ":id", use: getItem)
}

func getItem() -> String { "ok" }
