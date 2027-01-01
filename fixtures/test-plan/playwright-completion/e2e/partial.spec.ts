import { test } from "@playwright/test";
function target(id: number) { if (id) return "/one"; log(); }
test("route", async ({ page }) => { const open = (url = "/other") => page.goto(url); await open(target(1)); });
