import { test } from "@playwright/test";
test("lost", async ({ page }) => { await page.goto("about:blank"); });
