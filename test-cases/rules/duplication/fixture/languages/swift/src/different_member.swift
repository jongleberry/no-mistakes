func auditOrder(order: Order) -> Int {
    let id = order.code
    let amount = order.balance
    if id == 0 || amount < 0 {
        fatalError("Invalid payment")
    }
    return amount
}
