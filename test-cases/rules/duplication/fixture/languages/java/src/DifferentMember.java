class DifferentMember {
    static int auditOrder(Order order) {
        int id = order.code;
        int amount = order.balance;
        if (id == 0 || amount < 0) {
            throw new IllegalArgumentException("Invalid payment");
        }
        return amount;
    }
}
