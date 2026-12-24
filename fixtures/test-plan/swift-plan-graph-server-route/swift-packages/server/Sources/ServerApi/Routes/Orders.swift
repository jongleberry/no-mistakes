import Vapor

func registerOrderRoutes(_ app: Application) {
    app.get("api", "orders", ":id", use: getOrder)
}
