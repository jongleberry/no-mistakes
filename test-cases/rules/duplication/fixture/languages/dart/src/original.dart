int sendOrder(Order order) {
  final id = order.id;
  final amount = order.amount;
  if (id == 0 || amount < 0) {
    throw ArgumentError("Invalid payment");
  }
  return amount;
}
