import { test } from "@playwright/test";
function target(id: number) { try { return "/one"; } catch { return "/two"; } }
test("route", async ({ page }) => { await page.goto(target(1)); });
