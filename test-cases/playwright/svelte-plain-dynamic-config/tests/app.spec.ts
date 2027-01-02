import { test } from "@playwright/test";
test("app", async ({ page }) => { await page.goto("/"); });
