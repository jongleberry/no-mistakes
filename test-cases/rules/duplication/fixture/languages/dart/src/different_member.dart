int auditOrder(Order order) {
  final id = order.code;
  final amount = order.balance;
  if (id == 0 || amount < 0) {
    throw ArgumentError("Invalid payment");
  }
  return amount;
}
