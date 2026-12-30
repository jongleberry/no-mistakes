import { test } from "@playwright/test";
function target(id: number) { switch (id) { case 1: break; default: return "/one"; } }
test("route", async ({ page }) => { const open = (url = "/other") => page.goto(url); await open(target(1)); });
