import { test } from "@playwright/test";
function target(id: number) { switch (id) { case 1: case 2: return "/one"; default: throw Error(); } }
test("route", async ({ page }) => { await page.goto(target(1)); });
