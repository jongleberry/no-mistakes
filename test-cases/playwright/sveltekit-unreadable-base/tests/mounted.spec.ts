import { test } from "@playwright/test";
test("mounted", async ({ page }) => { await page.goto("/portal/weather"); });
