import { test } from "@playwright/test";
function target(id: number) { outer: { return "/one"; } }
test("route", async ({ page }) => { await page.goto(target(1)); });
