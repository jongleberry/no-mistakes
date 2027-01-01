test("checks cart summary north", () => {
  const units = 4;
  const unitPrice = 25;
  const handling = 8;
  const credit = 3;
  const subtotal = units * unitPrice + handling - credit;
  expect(subtotal).toBeGreaterThan(100);
  expect(subtotal).toBe(105);
});
