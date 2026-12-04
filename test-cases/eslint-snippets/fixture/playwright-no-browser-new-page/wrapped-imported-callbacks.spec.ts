import { runHook, runTest } from "./imported-callbacks";

(require as typeof require)("@playwright/test").test("wrapped test", runTest);
(require as typeof require)("@playwright/test").test.beforeEach(runHook);

(require as typeof require)("@playwright/test").test(
  "wrapped local callback",
  async ({ browser }) => {
    await browser.newPage();
  },
);

import { test } from "@playwright/test";

test("direct local callback", async ({ browser }) => {
  await browser.newPage();
});
