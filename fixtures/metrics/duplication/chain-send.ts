export function send(order: Order) {
  const customer = order.customer;
  const amount = order.amount;
  const currency = order.currency;
  audit("send");
  const fee = computeFee(amount, currency);
  const total = amount + fee;
  recordPayment(customer, total, currency);

  audit("sync");
  const entry = ledger.read(customer, currency);
  const credit = ledger.credit(entry, total);
  return ledger.store(credit, customer);
}
