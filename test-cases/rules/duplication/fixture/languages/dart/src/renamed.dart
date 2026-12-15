int refundOrder(Refund refund) {
  final key = refund.id;
  final total = refund.amount;
  if (key == 0 || total < 0) {
    throw ArgumentError("Invalid payment");
  }
  return total;
}
