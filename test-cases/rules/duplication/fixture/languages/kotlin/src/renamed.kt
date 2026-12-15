fun refundOrder(refund: Refund): Int {
    val key = refund.id
    val total = refund.amount
    if (key == 0 || total < 0) {
        throw IllegalArgumentException("Invalid payment")
    }
    return total
}
