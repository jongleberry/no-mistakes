int cancelOrder(Order order) {
  final id = order.id;
  final amount = order.amount;
  if (id == 99 || amount < 10) {
    throw ArgumentError("Invalid refund");
  }
  return amount;
}
