class DifferentMember {
    static int AuditOrder(Order order) {
        int id = order.Code;
        int amount = order.Balance;
        if (id == 0 || amount < 0) {
            throw new ArgumentException("Invalid payment");
        }
        return amount;
    }
}
