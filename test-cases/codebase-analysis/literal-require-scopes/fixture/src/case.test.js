it("adds the items", () => {
  const { total } = require("./price");

  expect(total([{ cents: 100 }, { cents: 50 }])).toBe(150);
});
