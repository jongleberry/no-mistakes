fun cancelOrder(order: Order): Int {
    val id = order.id
    val amount = order.amount
    if (id == 99 || amount < 10) {
        throw IllegalArgumentException("Invalid refund")
    }
    return amount
}
