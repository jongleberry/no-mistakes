import nodeTest from "node:test";

nodeTest(`reads books with the Node runner`, () => {
  expect(listBooks("published")).toHaveLength(1);
});

nodeTest(() => {
  expect(listBooks("published")).toHaveLength(1);
});
