import { test } from "@playwright/test";
import { arrowVisit, capture, label, openRoost, visit } from "./navigation";

test("loop", async ({ page }) => {
  outer: for (const item of [1]) {
    await openRoost(page);
    break outer;
  }
});

test("factory", async ({ page }) => {
  await visit(page);
});

test("controls", async ({ page }) => {
  await label("roost");
  await capture(page);
  const visit = async (value: unknown) => Boolean(value);
  local: await visit(page);
});

test("arrow factory", async ({ page }) => {
  await arrowVisit(page);
});

test("standalone label", async ({ page }) => {
  label: await openRoost(page);
});
