import { describe, expect, it } from "vitest";

it("reads published books", () => {
  expect(listBooks("published")).toHaveLength(1);
}, 1000);
it("reads books from the public list", { timeout: 1000 }, () => {
  expect(listBooks("published")).toHaveLength(1)
});

describe("catalog", () => {
  it("loads the catalog", () => {
    loadCatalog();
  });
  it("loads and refreshes the catalog", () => {
    loadCatalog()
    refreshCatalog();
  });
  describe.skipIf(false)("other catalog", () => {
    it("loads and exports the catalog", () => {
      loadCatalog();
      exportCatalog();
    });
  });
});
