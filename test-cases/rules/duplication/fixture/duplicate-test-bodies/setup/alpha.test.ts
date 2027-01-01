const baseOrder = { subtotal: 120, shipping: 15, discount: 10 };

test("calculates order total", () => {
  const gross = baseOrder.subtotal + baseOrder.shipping;
  const net = gross - baseOrder.discount;
  expect(gross).toBe(135);
  expect(net).toBe(125);
});
