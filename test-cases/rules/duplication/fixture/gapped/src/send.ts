export function send(order: Order) {
  const customer = order.customer;
  const amount = order.amount;
  const currency = order.currency;
  audit("send");
  const fee = computeFee(amount, currency);
  const total = amount + fee;
  return recordPayment(customer, total, currency);
}
