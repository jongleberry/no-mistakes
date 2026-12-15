fun sendOrder(order: Order): Int {
    val id = order.id
    val amount = order.amount
    if (id == 0 || amount < 0) {
        throw IllegalArgumentException("Invalid payment")
    }
    return amount
}
