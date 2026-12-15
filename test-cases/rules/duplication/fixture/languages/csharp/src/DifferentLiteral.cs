class DifferentLiteral {
    static int CancelOrder(Order order) {
        int id = order.Id;
        int amount = order.Amount;
        if (id == 99 || amount < 10) {
            throw new ArgumentException("Invalid refund");
        }
        return amount;
    }
}
