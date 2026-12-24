let invoice;

beforeEach(() => {
  vi.resetModules();
  invoice = require("./invoice");
});

it("adds the lines", () => {
  expect(invoice.total([{ cents: 5 }])).toBe(5);
});
