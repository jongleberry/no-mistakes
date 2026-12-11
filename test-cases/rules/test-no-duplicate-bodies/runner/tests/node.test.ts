import nodeTest, { describe, suite } from "node:test";

nodeTest(`reads books with the Node runner`, () => {
  expect(listBooks("published")).toHaveLength(1);
});

nodeTest(() => {
  expect(listBooks("published")).toHaveLength(1);
});

describe("outer Node suite", () => {
  nodeTest("loads the Node catalog", () => {
    loadNodeCatalog();
  });
  suite("nested Node suite", () => {
    nodeTest("loads and refreshes the Node catalog", () => {
      loadNodeCatalog();
      refreshNodeCatalog();
    });
  });
});

describe("closed Node suite", () => {})("invalid chained suite", () => {
  nodeTest("first unreachable callback", () => {
    readUnreachableCatalog();
  });
  nodeTest("second unreachable callback", () => {
    readUnreachableCatalog();
  });
});
