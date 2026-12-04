import { expect, test as pwTest } from "@playwright/test";

pwTest("checks a heading", async ({ page }) => {
  await expect(page.getByRole("heading")).toBeVisible();
});

pwTest("clicks without leaving the page", async ({ page }) => {
  await page.getByRole("button", { name: "More" }).click();
});

function test(title, body) {
  return body({ page: title });
}

test("not a Playwright test", async ({ page }) => {
  await page.goto("/");
});
