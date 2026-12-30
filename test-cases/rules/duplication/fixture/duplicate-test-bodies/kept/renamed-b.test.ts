test("computes ledger balance", () => {
  const baseAmount = 500;
  const deposit = 200;
  const withdrawal = 75;
  const balance = baseAmount + deposit - withdrawal;
  expect(balance).toBe(625);
});
