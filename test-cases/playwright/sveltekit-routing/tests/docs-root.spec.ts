import { test } from "@playwright/test";
test("docs root", async ({ page }) => { await page.goto("/docs"); });
