let price;

beforeEach(() => {
  vi.resetModules();
  price = require("./price");
});

it("adds the items", () => {
  expect(price.total([{ cents: 100 }, { cents: 50 }])).toBe(150);
});
