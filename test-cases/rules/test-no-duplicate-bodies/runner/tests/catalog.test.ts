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

describe("catalog export", () => {
  // no-mistakes-disable-next-line test-no-duplicate-bodies: verifies the setup independently
  it("prepares an export", () => {
    prepareExport();
  });
  // no-mistakes-disable-next-line test-no-duplicate-bodies: verifies the submitted export
  it("prepares and submits an export", () => {
    prepareExport();
    submitExport();
  });
});
