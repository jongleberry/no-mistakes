export function send(order: Order) {
  const customer = order.customer;
  const amount = order.amount;
  const currency = order.currency;
  audit("left");
  const fee = computeFee(amount, currency);
  const total = amount + fee;
  recordPayment(customer, total, currency);

  audit("late-left");
  const entry = ledger.read(customer, currency);
  const credit = ledger.credit(entry, total);
  return ledger.store(credit, customer);
}
