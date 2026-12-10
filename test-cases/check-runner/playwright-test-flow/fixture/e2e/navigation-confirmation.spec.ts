import { expect } from "@playwright/test";
import { suite as other } from "../support/other-runner";
import { test as scenario } from "../support/registrars";

scenario.describe.serial.only("orders", { tag: ["@smoke"] }, () => {
  scenario.describe("list", () => {
    scenario("confirms the destination in a tagged suite", async ({ page }) => {
      await page.goto("/orders");
      await page.waitForURL("/orders");
    });
  });
});

scenario.describe("availability @smoke", () => {
  scenario("still requires a destination check", async ({ page }) => {
    await page.goto("/availability");
  });
});

scenario("a URL wait does not satisfy the interaction requirement", async ({ page }) => {
  await page.goto("/orders");
  await page.waitForURL("/orders");
});

scenario("an unawaited URL wait does not confirm navigation", async ({ page }) => {
  await page.goto("/orders");
  page.waitForURL("/orders");
  await page.getByRole("button", { name: "Refresh" }).click();
});

scenario("a URL wait on another page does not confirm navigation", async ({ page, context }) => {
  const otherPage = await context.newPage();
  await page.goto("/orders");
  await otherPage.waitForURL("/orders");
  await page.getByRole("button", { name: "Refresh" }).click();
});

other.describe("a different runner", { tag: "@smoke" }, () => {
  scenario("inherits tags only from Playwright suites", async ({ page }) => {
    await page.goto("/orders");
    await expect(page).toHaveURL("/orders");
  });
});

scenario.describe(`availability @smoke`, () => {
  scenario("inherits a smoke tag from a static template title", async ({ page }) => {
    await page.goto("/availability");
    await page.waitForURL("/availability");
  });
});

scenario.describe("catalog", { ...{ tag: "@smoke" } }, () => {
  scenario("inherits a smoke tag from inline details", async ({ page }) => {
    await page.goto("/catalog");
    await page.waitForURL("/catalog");
  });
});

scenario.describe("catalog", { tag: "@smoke", ...{ tag: "@regression" } }, () => {
  scenario("uses the final tag from inline details", async ({ page }) => {
    await page.goto("/catalog");
    await page.waitForURL("/catalog");
  });
});
