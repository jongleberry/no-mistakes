import { test } from "@playwright/test";
test("reset root", async ({ page }) => { await page.goto("/dashboard/reset-root"); });
