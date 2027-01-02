import { test } from "@playwright/test";
test("about root", async ({ page }) => { await page.goto("/about"); });
