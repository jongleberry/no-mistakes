import { expect, test } from "@playwright/test";
import { Aviary } from "./visit";

test("open aviary", async ({ page }) => {
  await new Aviary(page).arrive();
  await expect(page.getByRole("heading")).toHaveText("Roost");
});

test.skip("inactive", async ({ page }) => {
  await new Aviary(page).arrive();
});
