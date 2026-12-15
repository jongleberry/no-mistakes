class Renamed {
    static int RefundOrder(Refund refund) {
        int key = refund.Id;
        int total = refund.Amount;
        if (key == 0 || total < 0) {
            throw new ArgumentException("Invalid payment");
        }
        return total;
    }
}
