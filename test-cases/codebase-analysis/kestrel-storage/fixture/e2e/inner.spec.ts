import { test } from "@playwright/test";
test("inner", async ({ page }) => { await page.goto("about:blank"); });
