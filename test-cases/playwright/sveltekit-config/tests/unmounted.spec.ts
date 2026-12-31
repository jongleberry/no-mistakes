import { test } from "@playwright/test";
test("unmounted", async ({ page }) => { await page.goto("/status"); });
