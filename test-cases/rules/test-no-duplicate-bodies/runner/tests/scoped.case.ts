import { test } from "@playwright/test";
import { describe, it } from "vitest";

test.describe(() => {
  test("[open](https://example.com)", () => {
    prepareCatalog();
  });
  test("![status](https://example.com/status.png)", () => {
    prepareCatalog();
    refreshCatalog();
  });
});

describe("concise catalog", () => (
  it("opens the concise catalog", () => {
    openConciseCatalog();
  }),
  it("opens and pages the concise catalog", () => {
    openConciseCatalog();
    pageConciseCatalog();
  })
));

describe(() => {
  it("first invalid suite entry", () => {
    loadInvalidSuite();
  });
  it("second invalid suite entry", () => {
    loadInvalidSuite();
  });
});

it("valid timeout", () => {
  checkDeadline();
}, 1000);
it("invalid trailing options", () => {
  checkDeadline();
}, { retry: 1 });

it("invalid trailing array", () => {
  checkDeadline();
}, []);
it("two callbacks are invalid", () => {
  checkDeadline();
}, () => {
  checkDeadline();
});
