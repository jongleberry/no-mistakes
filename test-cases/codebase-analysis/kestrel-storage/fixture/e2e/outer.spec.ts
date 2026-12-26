import { test } from "@playwright/test";
test("outer", async ({ page }) => { await page.goto("about:blank"); });
