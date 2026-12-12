import { expect } from "@playwright/test";
import { test as browse } from "../../support/registrars";

browse("opens item details", async ({ page }) => {
  await page.goto("/items/1");
  await expect(page).toHaveURL("/items/1");
  await page.getByRole("button", { name: "Save" }).click();
});
