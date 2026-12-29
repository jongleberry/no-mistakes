import { test } from "@playwright/test";

const name = "Save";

test("submit", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name }).click();
  const label = "Save";
  await page.getByText(label).click();
  await page.getByTestId("save").click();
});
