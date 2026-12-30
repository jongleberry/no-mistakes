import { test } from "@playwright/test";
function target(id: number) { while (true) { if (id) return "/one"; break; } }
test("route", async ({ page }) => { const open = (url = "/other") => page.goto(url); await open(target(1)); });
