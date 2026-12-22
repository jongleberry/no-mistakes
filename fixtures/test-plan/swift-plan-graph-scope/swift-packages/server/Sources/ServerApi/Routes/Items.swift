import Vapor

func registerItemRoutes(_ app: Application) {
    app.get("api", "items", ":id", use: getItem)
}
