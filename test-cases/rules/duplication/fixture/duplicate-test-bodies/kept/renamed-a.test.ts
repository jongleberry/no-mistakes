test("computes ledger balance", () => {
  const opening = 500;
  const deposit = 200;
  const withdrawal = 75;
  const balance = opening + deposit - withdrawal;
  expect(balance).toBe(625);
});
