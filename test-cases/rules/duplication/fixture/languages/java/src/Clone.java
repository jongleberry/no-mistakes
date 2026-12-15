class Original {
    static int sendOrder(Order order) {
        int id = order.id;
        int amount = order.amount;
        if (id == 0 || amount < 0) {
            throw new IllegalArgumentException("Invalid payment");
        }
        return amount;
    }
}
