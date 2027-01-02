import { test } from "@playwright/test";
test("docs deep", async ({ page }) => { await page.goto("/docs/a/b"); });
