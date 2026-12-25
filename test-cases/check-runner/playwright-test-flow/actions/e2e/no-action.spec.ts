import { expect } from "@playwright/test";
import { test } from "../support";

test("only checks that the button can be hovered", async ({ page }) => {
  await page.goto("/account");
  await page.getByRole("button", { name: "Account" }).hover({ trial: true });
  await expect(page.getByRole("menu")).toBeHidden();
});

test("only checks that the selector can be hovered", async ({ page }) => {
  await page.goto("/account");
  await page.hover("#account", { trial: true });
  await expect(page.getByRole("menu")).toBeHidden();
});

test("only checks that the box can be set", async ({ page }) => {
  await page.goto("/settings");
  await page.getByRole("checkbox", { name: "Alerts" }).setChecked(true, { trial: true });
  await expect(page.getByText("Saved")).toBeHidden();
});

test("only checks that the selected box can be set", async ({ page }) => {
  await page.goto("/settings");
  await page.setChecked("#alerts", true, { trial: true });
  await expect(page.getByText("Saved")).toBeHidden();
});

test("only moves the focus and the mouse", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("searchbox").focus();
  await page.mouse.move(10, 10);
  await expect(page.getByRole("row")).toHaveCount(3);
});

test("does not wait for the hover", async ({ page }) => {
  await page.goto("/account");
  page.getByRole("button", { name: "Account" }).hover();
  await expect(page.getByRole("menu")).toBeVisible();
});
