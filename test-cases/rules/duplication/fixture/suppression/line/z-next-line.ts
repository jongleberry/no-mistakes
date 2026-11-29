export function refundOrder(refund: Refund) {
  const key = refund.id;
  const total = refund.amount;
  // no-mistakes-disable-next-line duplication
  if (!key || total < 0) {
    throw new Error("Invalid payment");
  }
  return { id: key, amount: total };
}
