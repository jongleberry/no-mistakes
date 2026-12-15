func sendOrder(order: Order) -> Int {
    let id = order.id
    let amount = order.amount
    if id == 0 || amount < 0 {
        fatalError("Invalid payment")
    }
    return amount
}
