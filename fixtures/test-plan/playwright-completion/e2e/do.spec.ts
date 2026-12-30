import { test } from "@playwright/test";
function target(id: number) { do { if (id) return "/one"; } while (true); }
test("route", async ({ page }) => { await page.goto(target(1)); });
