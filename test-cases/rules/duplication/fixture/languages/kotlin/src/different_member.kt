fun auditOrder(order: Order): Int {
    val id = order.code
    val amount = order.balance
    if (id == 0 || amount < 0) {
        throw IllegalArgumentException("Invalid payment")
    }
    return amount
}
