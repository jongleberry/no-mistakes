it("formats money", () => {
  const { format } = require("@store/money");

  expect(format(150)).toBe("$1.50");
});
