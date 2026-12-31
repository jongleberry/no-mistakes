import { test } from "@playwright/test";
test("leaf", async ({ page }) => { await page.goto("/dashboard/leaf"); });
