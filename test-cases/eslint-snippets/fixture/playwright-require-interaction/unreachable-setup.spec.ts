import { test } from "@playwright/test";

true ? null : test.beforeAll(async () => {});
false && test.beforeEach(async () => {});
true || test.beforeAll(async () => {});
0 ?? test.beforeEach(async () => {});

if (false) {
  test.beforeEach(async () => {});
}

if (true) {
  test.describe("reachable block", () => {
    test("opening orders needs an interaction", async ({ page }) => {
      await page.goto("/orders");
    });
  });
} else {
  test.beforeAll(async () => {});
}
