func cancelOrder(order: Order) -> Int {
    let id = order.id
    let amount = order.amount
    if id == 99 || amount < 10 {
        fatalError("Invalid refund")
    }
    return amount
}
