it("adds the lines", () => {
  const { total } = require("./invoice");

  expect(total([{ cents: 5 }])).toBe(5);
});
