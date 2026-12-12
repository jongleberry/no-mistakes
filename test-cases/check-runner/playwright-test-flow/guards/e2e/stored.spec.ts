import { expect } from "@playwright/test";
import { test, buildRegistrar } from "../support";
import { Panels } from "../panels";

(await buildRegistrar())("conditional factory", process.env.MODE
  ? async () => {}
  : async ({ page }) => page.goto("/"));

test("same field @smoke", async ({ page }) => {
  const panels = new Panels(page);
  await page.goto("/");
  await expect(panels.first.getByText("Ready").and(panels.first.getByRole("heading"))).toBeVisible();
});

test("different fields @smoke", async ({ page }) => {
  const panels = new Panels(page);
  await page.goto("/");
  await expect(panels.first.getByText("Ready").and(panels.second.getByRole("heading"))).toBeVisible();
});

test("different instances @smoke", async ({ page, context }) => {
  const other = await context.newPage();
  const left = new Panels(page);
  const right = new Panels(other);
  await page.goto("/");
  await expect(left.first.getByText("Ready").and(right.first.getByRole("heading"))).toBeVisible();
});

test("equivalent indexed paths @smoke", async ({ page }) => {
  await page.goto("/");
  const left = page.frameLocator(`iframe`).nth(0);
  const right = page.locator("iframe").contentFrame().nth(0);
  await expect(left.getByText("Ready").or(right.getByRole("heading"))).toBeVisible();
});

test("different frame indexes @smoke", async ({ page }) => {
  await page.goto("/");
  const left = page.frameLocator("iframe").nth(0);
  const right = page.frameLocator("iframe").nth(1);
  await expect(left.getByText("Ready").or(right.getByRole("heading"))).toBeVisible();
});

test("equivalent first and last indexes @smoke", async ({ page }) => {
  await page.goto("/");
  const frames = page.frameLocator("iframe");
  await expect(frames.first().getByText(/Ready/).or(frames.nth(0).getByRole("heading"))).toBeVisible();
  await page.goto("/last");
  await expect(frames.last().getByText("Ready").or(frames.nth(-1).getByRole("heading"))).toBeVisible();
});

test("computed negative index @smoke", async ({ page }) => {
  const index = 1;
  await page.goto("/");
  await expect(page.frameLocator("iframe").nth(-index).getByText("Ready")).toBeVisible();
});
