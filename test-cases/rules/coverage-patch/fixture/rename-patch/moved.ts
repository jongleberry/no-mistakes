export function total(price: number, tax: number) {
  const subtotal = Math.max(0, price);
  const taxAmount = subtotal * tax;
  const totalAmount = subtotal + taxAmount;
  return Math.ceil(totalAmount);
}
