export function sendOrder(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}

export function refundOrder(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}

export function previewOrder(order: Order) {
  return order.id;
}
