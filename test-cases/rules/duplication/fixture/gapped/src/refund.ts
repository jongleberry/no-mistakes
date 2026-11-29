export function refund(order: Order) {
  const customer = order.customer;
  const amount = order.amount;
  const currency = order.currency;
  audit("refund");
  const fee = computeFee(amount, currency);
  const total = amount + fee;
  return recordPayment(customer, total, currency);
}
