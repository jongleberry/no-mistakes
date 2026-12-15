class Renamed {
    static int refundOrder(Refund refund) {
        int key = refund.id;
        int total = refund.amount;
        if (key == 0 || total < 0) {
            throw new IllegalArgumentException("Invalid payment");
        }
        return total;
    }
}
