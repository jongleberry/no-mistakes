import { test } from "@playwright/test";
test("root", async ({ page }) => { await page.goto("/weather"); });
