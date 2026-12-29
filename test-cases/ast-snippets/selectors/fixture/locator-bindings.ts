import { test as it } from "@playwright/test";

const label = "Save";
it.describe("form", () => {
  it.beforeEach(async ({ page }) => {
    await page.getByText(label).click();
  });

  it("submit", async ({ page }) => {
    const name = `Confirm`;
    await page.getByRole("button", { name }).click();
    await page.getByLabel(label).fill("ok");
  });
});

function visit(page, label) {
  return page.getByText(label);
}
