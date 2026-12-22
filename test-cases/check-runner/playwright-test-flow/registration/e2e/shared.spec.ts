import { test as run } from "./fixture";
import { test as scenario } from "@suite/fixture";
import { test as other } from "./fixture.js";
import { expect } from "@playwright/test";

run.describe("catalog", () => {
  run("opens", async ({ page }) => {
    await page.goto("/");
  });
});
scenario("loads", async ({ page }) => {
  await page.goto("/");
});
other("unregistered", async ({ page }) => {
  await page.goto("/");
});
run("checked", async ({ page }) => {
  await page.goto("/");
  await expect(page).toHaveURL("/");
  await page.getByText("Open").click();
});
const extended = scenario.extend({});
extended.describe("nested", () => {
  extended("loads", async ({ page }) => {
    await page.goto("/");
  });
});
extended.describe("preview @smoke", () => {
  extended("checked", async ({ page }) => {
    await page.goto("/");
    await expect(page).toHaveURL("/");
  });
});
