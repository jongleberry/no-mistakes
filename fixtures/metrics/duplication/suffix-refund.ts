export function refund(order: Order) {
  const customer = order.customer;
  const amount = order.amount;
  const currency = order.currency;
  audit("right", 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16);
  const fee = computeFee(amount, currency);
  const total = amount + fee;
  recordPayment(customer, total, currency);

  audit("late-right");
  const entry = ledger.read(customer, currency);
  const credit = ledger.credit(entry, total);
  return ledger.store(credit, customer);
}
