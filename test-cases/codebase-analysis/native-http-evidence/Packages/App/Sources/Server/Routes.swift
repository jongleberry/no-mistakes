import Vapor

func registerOrders(_ routes: RoutesBuilder) {
    routes.post("orders", use: createOrder)
}

func routes(_ app: Application, dynamicPrefix: String) {
    let api = app.grouped("api")
    api.group("v1") { v1 in
        registerOrders(v1)
        v1.get("orders", use: listOrders)
    }
    let dynamicGroup = app.grouped(dynamicPrefix)
    dynamicGroup.get("ignored", use: listOrders)
    let unknown = CustomThing()
    unknown.get("ignored-unknown", use: listOrders)
}
