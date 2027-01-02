import { test } from "@playwright/test";
test("mounted", async ({ page }) => { await page.goto("/env-base/weather"); });
