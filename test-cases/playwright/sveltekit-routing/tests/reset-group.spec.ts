import { test } from "@playwright/test";
test("reset group", async ({ page }) => { await page.goto("/dashboard/reset-group"); });
