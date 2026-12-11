import { expect } from "@playwright/test";
import AnonymousOrders from "../support/anonymous-orders";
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

scenario("follows navigation through an anonymous default page object", async ({ page }) => {
  const orders = new AnonymousOrders(page);
  await orders.open();
});

scenario.describe("smoke annotation", {
  tag: ["@setup", ...["@smoke"]],
  annotation: [],
  ...{ unrelated() {} },
}, () => {
  scenario("inherits the smoke tag from an inline array spread", async ({ page }) => {
    await page.goto("/orders");
    await page.waitForURL("/orders");
  });
});

const detailKey: string = "tag";
scenario.describe("computed tag", { tag: "@smoke", ...{ [detailKey]: "@regression" } }, () => {
  scenario("requires action when a computed property can override smoke", async ({ page }) => {
    await page.goto("/orders");
    await page.waitForURL("/orders");
  });
});

const details = { tag: "@regression" };
scenario.describe("unknown spread", { tag: "@smoke", ...details }, () => {
  scenario("requires action when an unresolved spread can override smoke", async ({ page }) => {
    await page.goto("/orders");
    await page.waitForURL("/orders");
  });
});

scenario.describe("accessor tag", { tag: "@smoke", ...{ get tag() { return "@regression"; } } }, () => {
  scenario("requires action when an accessor can override smoke", async ({ page }) => {
    await page.goto("/orders");
    await page.waitForURL("/orders");
  });
});

const regularTag = "@regression";
scenario.describe("non-smoke tag", { tag: regularTag }, () => {
  scenario("requires action when the tag is an expression", async ({ page }) => {
    await page.goto("/orders");
    await page.waitForURL("/orders");
  });
});
