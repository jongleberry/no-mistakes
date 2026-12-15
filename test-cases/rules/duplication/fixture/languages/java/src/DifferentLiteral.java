class DifferentLiteral {
    static int cancelOrder(Order order) {
        int id = order.id;
        int amount = order.amount;
        if (id == 99 || amount < 10) {
            throw new IllegalArgumentException("Invalid refund");
        }
        return amount;
    }
}
