import { test } from "@playwright/test";
function target(id: number) { out: { if (id) break out; return "/one"; } }
test("route", async ({ page }) => { const open = (url = "/other") => page.goto(url); await open(target(1)); });
