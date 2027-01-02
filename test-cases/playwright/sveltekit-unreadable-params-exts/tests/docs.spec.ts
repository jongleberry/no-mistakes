import { test } from "@playwright/test";
test("docs", async ({ page }) => { await page.goto("/docs"); });
