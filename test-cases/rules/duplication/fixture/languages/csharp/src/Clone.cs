class Original {
    static int SendOrder(Order order) {
        int id = order.Id;
        int amount = order.Amount;
        if (id == 0 || amount < 0) {
            throw new ArgumentException("Invalid payment");
        }
        return amount;
    }
}
