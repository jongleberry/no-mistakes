export function sendOrder(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) { // no-mistakes-disable-line duplication
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
