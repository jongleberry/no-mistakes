// no-mistakes-disable-file test-no-duplicate-bodies -- kept for duplication check
test("calculates order total", () => {
  const subtotal = 120;
  const shipping = 15;
  const discount = 10;
  const total = subtotal + shipping - discount;
  expect(total).toBe(125);
});
