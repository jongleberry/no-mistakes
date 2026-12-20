import Vapor

func routes(_ app: Application) {
    app.get("orders", use: listOrders)
}

func listOrders() -> String {
    return "list"
}
