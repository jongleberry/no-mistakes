import { test } from "@playwright/test";
test("status", async ({ page }) => { await page.goto("/portal/status"); });
