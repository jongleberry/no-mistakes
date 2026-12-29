import { test as it } from "./fixture";

it("submit", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Save" }).click();
});
