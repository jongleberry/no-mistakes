func refundOrder(refund: Refund) -> Int {
    let key = refund.id
    let total = refund.amount
    if key == 0 || total < 0 {
        fatalError("Invalid payment")
    }
    return total
}
